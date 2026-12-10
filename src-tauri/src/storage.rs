//! 文件存储：读写条目、快照、目录扫描。所有路径操作都收口在这里。

use crate::entry;
use crate::error::AppError;
use crate::rev;
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// 每个日期最多保留的快照份数。
const SNAPSHOT_KEEP: usize = 20;
/// 搜索命中上限。
const SEARCH_MAX_HITS: usize = 200;

#[derive(Debug, Serialize)]
pub struct EntryInfo {
    pub date: String, // YYYY-MM-DD
    pub path: String,
    #[serde(rename = "mtimeMs")]
    pub mtime_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct SearchHit {
    pub date: String,
    pub text: String,
}

#[derive(Debug)]
pub struct ReadResult {
    pub entry: entry::Entry,
    pub rev: String,
    pub exists: bool,
}

/// 校验年月日三段：定宽 + 全数字 + 合理取值范围。
fn is_date_parts(y: &str, m: &str, d: &str) -> bool {
    if y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return false;
    }
    if !y.chars().all(|c| c.is_ascii_digit())
        || !m.chars().all(|c| c.is_ascii_digit())
        || !d.chars().all(|c| c.is_ascii_digit())
    {
        return false;
    }
    let (mi, di): (u32, u32) = match (m.parse(), d.parse()) {
        (Ok(mi), Ok(di)) => (mi, di),
        _ => return false,
    };
    (1..=12).contains(&mi) && (1..=31).contains(&di)
}

/// 把 `YYYY-MM-DD` 拆成 (年, 月, 日)，并校验各段。
fn split_date(date: &str) -> Option<(&str, &str, &str)> {
    let mut parts = date.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }
    if !is_date_parts(y, m, d) {
        return None;
    }
    Some((y, m, d))
}

/// 目录扫描用：接受 `YYYY_MM_DD.md` 与 `YYYY-MM-DD.md`，返回规范化的 `YYYY-MM-DD`。
fn parse_file_name(name: &str) -> Option<String> {
    let stem = name.strip_suffix(".md")?;
    let parts: Vec<&str> = if stem.contains('_') {
        stem.split('_').collect()
    } else {
        stem.split('-').collect()
    };
    if parts.len() != 3 {
        return None;
    }
    let (y, m, d) = (parts[0], parts[1], parts[2]);
    if !is_date_parts(y, m, d) {
        return None;
    }
    Some(format!("{y}-{m}-{d}"))
}

/// 日期 → 文件名。非法日期返回 `AppError::invalid`。
pub fn file_name_for(date: &str) -> Result<String, AppError> {
    if split_date(date).is_none() {
        return Err(AppError::invalid(format!("日期格式应为 YYYY-MM-DD: {date}")));
    }
    Ok(format!("{}.md", date.replace('-', "_")))
}

/// 日期 → 绝对路径。
pub fn path_for(root: &Path, date: &str) -> Result<PathBuf, AppError> {
    Ok(root.join(file_name_for(date)?))
}

fn mtime_ms(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn unix_nanos() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// 读文件内容；文件不存在返回 `None`（其他 IO 错误照常报错）。
fn read_optional(path: &Path) -> Result<Option<String>, AppError> {
    match fs::read_to_string(path) {
        Ok(content) => Ok(Some(content)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(AppError::io(format!("读取 {} 失败: {e}", path.display()))),
    }
}

pub fn list_entries(root: &Path) -> Result<Vec<EntryInfo>, AppError> {
    let rd = fs::read_dir(root).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => {
            AppError::not_found(format!("日记目录不存在: {}", root.display()))
        }
        _ => AppError::io(format!("读取目录 {} 失败: {e}", root.display())),
    })?;
    let mut out = Vec::new();
    for item in rd {
        let item = item.map_err(|e| AppError::io(e.to_string()))?;
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        // 临时文件（`.YYYY_MM_DD.<pid>.<nanos>.tmp`）、备份文件、非日期文件都在这里被跳过
        let Some(date) = parse_file_name(name) else { continue };
        out.push(EntryInfo {
            date,
            path: path.to_string_lossy().to_string(),
            mtime_ms: mtime_ms(&path),
        });
    }
    out.sort_by(|a, b| a.date.cmp(&b.date));
    Ok(out)
}

/// 读条目。文件不存在时返回空条目 + `rev = "absent"` + `exists = false`。
pub fn read_entry(root: &Path, date: &str) -> Result<ReadResult, AppError> {
    let path = path_for(root, date)?;
    match read_optional(&path)? {
        Some(content) => Ok(ReadResult {
            rev: rev::for_content(&content),
            entry: entry::parse(&content),
            exists: true,
        }),
        None => Ok(ReadResult {
            entry: entry::parse(""),
            rev: rev::ABSENT.to_string(),
            exists: false,
        }),
    }
}

/// 保存条目，返回新内容的 rev。语义与 `commands::write_entry` 一致。
///
/// 顺序固定为：读盘算 rev → 渲染新内容 → 内容无变化则直接返回 → 版本校验 →
/// 快照旧文件 → 原子写。
pub fn save_entry(
    app_data: &Path,
    root: &Path,
    date: &str,
    blocks: &[entry::EditedBlock],
    base_rev: &str,
    force: bool,
) -> Result<String, AppError> {
    let path = path_for(root, date)?;

    // a. 读当前内容并算 rev。与下面的版本校验紧邻，中间不插入任何其他操作。
    let current = read_optional(&path)?;
    let cur_content = current.as_deref().unwrap_or("");
    let cur_rev = if current.is_some() {
        rev::for_content(cur_content)
    } else {
        rev::ABSENT.to_string()
    };

    // b. 用磁盘内容解析，保证未编辑块的附件行归属正确。
    let parsed = entry::parse(cur_content);
    // 越界索引有两种可能：
    //   - rev 一致 → 前端真的发错了（真正的 bug，报 invalid）；
    //   - rev 不一致 → 磁盘在别处增删了块，本地索引过期。这种情况必须优先报
    //     conflict，否则用户会失去「重新加载」这条出路（N1）。
    let rev_mismatch = !force && base_rev != cur_rev;
    let new_content = match entry::render(&parsed, blocks) {
        Ok(content) => content,
        Err(_) if rev_mismatch => {
            return Err(AppError::conflict(format!(
                "{date} 在别处被修改（磁盘 {cur_rev}，请求 {base_rev}）"
            )))
        }
        Err(e) => return Err(e),
    };

    // c. 内容完全一致：不写盘、不做快照。
    if new_content == cur_content {
        return Ok(cur_rev);
    }

    // d. 版本校验：只有强制覆盖才跳过。
    if rev_mismatch {
        return Err(AppError::conflict(format!(
            "{date} 在别处被修改（磁盘 {cur_rev}，请求 {base_rev}）"
        )));
    }

    // e. 快照旧文件（仅当它存在）→ 原子写。
    if current.is_some() {
        snapshot(app_data, &path, date, &cur_rev)?;
    }
    atomic_write(&path, &new_content)?;

    // f. 返回新内容的 rev。
    Ok(rev::for_content(&new_content))
}

/// 把旧文件复制到 `app_data/backups/<date>/`，按文件名保留最近 20 份。
/// 快照文件名的时间戳前缀：旧版本是毫秒（13 位），新版本是纳秒（20 位定宽）。
///
/// 两者混在同一目录时不能按字符串排序——`"0179679..." < "1796796..."`，
/// 新快照会被当成最旧的删掉。必须解析成数字比较。
fn snapshot_stamp(path: &Path) -> u128 {
    path.file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.parse::<u128>().ok())
        .unwrap_or(0)
}

fn snapshot(app_data: &Path, src: &Path, date: &str, cur_rev: &str) -> Result<(), AppError> {
    let dir = app_data.join("backups").join(date);
    fs::create_dir_all(&dir)
        .map_err(|e| AppError::io(format!("创建备份目录 {} 失败: {e}", dir.display())))?;

    let hash: String = cur_rev.chars().take(8).collect();
    let name = format!("{:020}-{hash}.md", unix_nanos());
    let dst = dir.join(name);
    fs::copy(src, &dst)
        .map_err(|e| AppError::io(format!("备份 {} 失败: {e}", src.display())))?;

    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| AppError::io(format!("读取备份目录 {} 失败: {e}", dir.display())))?
        .filter_map(|r| r.ok().map(|x| x.path()))
        .filter(|p| p.is_file())
        .collect();
    // 按时间戳数值排序（不能按字符串，见 snapshot_stamp）
    files.sort_by_key(|p| snapshot_stamp(p));
    if files.len() > SNAPSHOT_KEEP {
        for old in &files[..files.len() - SNAPSHOT_KEEP] {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

/// 原子写：同目录唯一临时名 → write_all + sync_all → rename。
/// 任何一步失败都删除临时文件，磁盘上的原文件保持原样。
pub(crate) fn atomic_write(path: &Path, content: &str) -> Result<(), AppError> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("entry")
        .to_string();
    let tmp = dir.join(format!(".{stem}.{}.{}.tmp", std::process::id(), unix_nanos()));

    let written = fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(content.as_bytes())?;
        f.sync_all()
    });
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(AppError::io(format!("写入临时文件 {} 失败: {e}", tmp.display())));
    }

    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(AppError::io(format!("替换 {} 失败: {e}", path.display())));
    }
    Ok(())
}

/// 全量搜索：大小写不敏感，date 降序，最多 200 条。
pub fn search(root: &Path, query: &str) -> Result<Vec<SearchHit>, AppError> {
    let q = query.to_lowercase();
    let mut hits = Vec::new();
    if q.is_empty() {
        return Ok(hits);
    }
    let mut entries = list_entries(root)?;
    entries.sort_by(|a, b| b.date.cmp(&a.date));
    for info in entries {
        if hits.len() >= SEARCH_MAX_HITS {
            break;
        }
        let Ok(content) = fs::read_to_string(Path::new(&info.path)) else { continue };
        let e = entry::parse(&content);
        for block in &e.blocks {
            let mut text = block.text.clone();
            for line in &block.soft_lines {
                text.push('\n');
                text.push_str(line);
            }
            if text.to_lowercase().contains(&q) {
                hits.push(SearchHit { date: info.date.clone(), text });
                if hits.len() >= SEARCH_MAX_HITS {
                    break;
                }
            }
        }
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::EditedBlock;
    use std::time::SystemTime;

    /// 每个测试独占的临时目录，drop 时删除。
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "diary-unit-{}-{}-{tag}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn root(&self) -> &Path {
            &self.0
        }

        fn app_data(&self) -> PathBuf {
            self.0.join("appdata")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn blocks(texts: &[&str]) -> Vec<EditedBlock> {
        texts
            .iter()
            .enumerate()
            .map(|(i, t)| EditedBlock {
                orig_index: Some(i),
                text: (*t).to_string(),
                soft_lines: Vec::new(),
            })
            .collect()
    }

    /// 新建块：前端给新增块传 `origIndex: undefined`，落到后端就是 `None`。
    fn new_blocks(texts: &[&str]) -> Vec<EditedBlock> {
        texts
            .iter()
            .map(|t| EditedBlock {
                orig_index: None,
                text: (*t).to_string(),
                soft_lines: Vec::new(),
            })
            .collect()
    }

    fn snapshot_count(app_data: &Path, date: &str) -> usize {
        match fs::read_dir(app_data.join("backups").join(date)) {
            Ok(rd) => rd.count(),
            Err(_) => 0,
        }
    }

    #[test]
    fn parses_both_file_name_styles() {
        assert_eq!(parse_file_name("2026_09_17.md"), Some("2026-09-17".into()));
        assert_eq!(parse_file_name("2026-09-17.md"), Some("2026-09-17".into()));
        assert_eq!(parse_file_name("2026_9_17.md"), None);
        assert_eq!(parse_file_name("2026_13_01.md"), None);
        assert_eq!(parse_file_name("notes.md"), None);
        assert_eq!(parse_file_name("2026_09_17.org"), None);
    }

    #[test]
    fn file_name_for_rejects_bad_dates() {
        assert_eq!(file_name_for("2026-09-17").unwrap(), "2026_09_17.md");
        for bad in ["2026-9-17", "2026/09/17", "", "2026-13-01", "2026-00-10", "20260917"] {
            let err = file_name_for(bad).unwrap_err();
            assert_eq!(err.code, "invalid", "{bad} 应被拒绝");
        }
    }

    #[test]
    fn path_for_joins_file_name() {
        let dir = TempDir::new("path");
        assert_eq!(path_for(dir.root(), "2026-09-17").unwrap(), dir.root().join("2026_09_17.md"));
        assert_eq!(path_for(dir.root(), "bad").unwrap_err().code, "invalid");
    }

    #[test]
    fn read_missing_entry_is_absent() {
        let dir = TempDir::new("read-missing");
        let r = read_entry(dir.root(), "2026-09-17").unwrap();
        assert!(!r.exists);
        assert_eq!(r.rev, "absent");
        assert!(r.entry.blocks.is_empty());
    }

    #[test]
    fn read_existing_entry_has_content_rev() {
        let dir = TempDir::new("read-existing");
        fs::write(dir.root().join("2026_09_17.md"), "- A").unwrap();
        let r = read_entry(dir.root(), "2026-09-17").unwrap();
        assert!(r.exists);
        assert_eq!(r.rev, rev::for_content("- A"));
        assert_eq!(r.entry.blocks.len(), 1);
    }

    #[test]
    fn save_creates_missing_file() {
        let dir = TempDir::new("save-new");
        let rev = save_entry(
            &dir.app_data(),
            dir.root(),
            "2026-09-17",
            &new_blocks(&["第一条"]),
            rev::ABSENT,
            false,
        )
        .unwrap();
        let content = fs::read_to_string(dir.root().join("2026_09_17.md")).unwrap();
        assert_eq!(content, "- 第一条");
        assert_eq!(rev, rev::for_content("- 第一条"));
        assert_eq!(snapshot_count(&dir.app_data(), "2026-09-17"), 0, "新文件不应有快照");
    }

    #[test]
    fn absent_base_rev_on_missing_file_succeeds_but_wrong_rev_fails() {
        let dir = TempDir::new("absent-rev");
        save_entry(
            &dir.app_data(),
            dir.root(),
            "2026-09-17",
            &new_blocks(&["A"]),
            rev::ABSENT,
            false,
        )
        .unwrap();

        let err = save_entry(
            &dir.app_data(),
            dir.root(),
            "2026-09-18",
            &new_blocks(&["B"]),
            "0000000000000000:0",
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, "conflict");
        assert!(!dir.root().join("2026_09_18.md").exists(), "冲突时不应创建文件");
    }

    #[test]
    fn stale_base_rev_fails_with_conflict_and_leaves_file_untouched() {
        let dir = TempDir::new("conflict");
        fs::write(dir.root().join("2026_09_17.md"), "- A").unwrap();

        let err = save_entry(
            &dir.app_data(),
            dir.root(),
            "2026-09-17",
            &blocks(&["A 改过"]),
            "0123456789abcdef:2",
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, "conflict");
        assert_eq!(fs::read_to_string(dir.root().join("2026_09_17.md")).unwrap(), "- A");
        assert_eq!(snapshot_count(&dir.app_data(), "2026-09-17"), 0, "冲突时不应快照");
    }

    #[test]
    fn force_overwrites_with_stale_base_rev() {
        let dir = TempDir::new("force");
        fs::write(dir.root().join("2026_09_17.md"), "- A").unwrap();

        let rev = save_entry(
            &dir.app_data(),
            dir.root(),
            "2026-09-17",
            &blocks(&["A 改过"]),
            "0123456789abcdef:2",
            true,
        )
        .unwrap();
        assert_eq!(fs::read_to_string(dir.root().join("2026_09_17.md")).unwrap(), "- A 改过");
        assert_eq!(rev, rev::for_content("- A 改过"));
        assert_eq!(snapshot_count(&dir.app_data(), "2026-09-17"), 1, "覆盖前应快照");
    }

    #[test]
    fn unchanged_content_does_not_write_or_snapshot() {
        let dir = TempDir::new("unchanged");
        let path = dir.root().join("2026_09_17.md");
        fs::write(&path, "- A\n- B").unwrap();
        let before_mtime = fs::metadata(&path).unwrap().modified().unwrap();
        let cur_rev = read_entry(dir.root(), "2026-09-17").unwrap().rev;

        let rev = save_entry(
            &dir.app_data(),
            dir.root(),
            "2026-09-17",
            &blocks(&["A", "B"]),
            &cur_rev,
            false,
        )
        .unwrap();

        assert_eq!(rev, cur_rev);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before_mtime, "不应写盘");
        assert_eq!(snapshot_count(&dir.app_data(), "2026-09-17"), 0, "不应快照");
        assert!(!dir.app_data().join("backups").exists(), "不应创建备份目录");
    }

    #[test]
    fn save_snapshots_old_file_with_rev_prefix() {
        let dir = TempDir::new("snapshot-name");
        fs::write(dir.root().join("2026_09_17.md"), "- A").unwrap();
        let cur_rev = read_entry(dir.root(), "2026-09-17").unwrap().rev;

        save_entry(&dir.app_data(), dir.root(), "2026-09-17", &blocks(&["B"]), &cur_rev, false)
            .unwrap();

        let names: Vec<String> = fs::read_dir(dir.app_data().join("backups").join("2026-09-17"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names.len(), 1);
        let name = &names[0];
        assert!(name.ends_with(".md"), "{name}");
        let (stamp, rest) = name.split_once('-').unwrap();
        assert_eq!(stamp.len(), 20, "纳秒时间戳定宽 20 位: {name}");
        assert_eq!(rest, format!("{}.md", &cur_rev[..8]));
    }

    #[test]
    fn snapshot_pruning_keeps_newest_20() {
        let dir = TempDir::new("prune");
        let path = dir.root().join("2026_09_17.md");
        fs::write(&path, "- 0").unwrap();

        for i in 1..=25 {
            let cur_rev = read_entry(dir.root(), "2026-09-17").unwrap().rev;
            let content = format!("- {i}");
            save_entry(
                &dir.app_data(),
                dir.root(),
                "2026-09-17",
                &blocks(&[&content[2..]]),
                &cur_rev,
                false,
            )
            .unwrap();
        }

        assert_eq!(snapshot_count(&dir.app_data(), "2026-09-17"), 20);
        // 最新一份快照应是倒数第二次保存的内容
        let mut names: Vec<String> = fs::read_dir(dir.app_data().join("backups").join("2026-09-17"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        let newest = dir
            .app_data()
            .join("backups")
            .join("2026-09-17")
            .join(names.last().unwrap());
        assert_eq!(fs::read_to_string(newest).unwrap(), "- 24");
    }

    #[test]
    fn atomic_write_leaves_no_temp_file() {
        let dir = TempDir::new("atomic");
        let path = dir.root().join("2026_09_17.md");
        atomic_write(&path, "- A").unwrap();
        atomic_write(&path, "- B").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "- B");
        let leftovers: Vec<String> = fs::read_dir(dir.root())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "残留临时文件: {leftovers:?}");
    }

    #[test]
    fn list_entries_skips_temp_files_and_sorts_asc() {
        let dir = TempDir::new("list");
        fs::write(dir.root().join("2026_09_17.md"), "- A").unwrap();
        fs::write(dir.root().join("2026_09_18.md"), "- B").unwrap();
        fs::write(dir.root().join(".2026_09_18.md.123.456.tmp"), "- B").unwrap();
        fs::write(dir.root().join("notes.md"), "x").unwrap();
        fs::create_dir_all(dir.root().join("subdir")).unwrap();

        let list = list_entries(dir.root()).unwrap();
        let dates: Vec<&str> = list.iter().map(|e| e.date.as_str()).collect();
        assert_eq!(dates, vec!["2026-09-17", "2026-09-18"]);

        let err = list_entries(&dir.root().join("不存在的目录")).unwrap_err();
        assert_eq!(err.code, "not_found");
    }

    #[test]
    fn search_is_case_insensitive_and_capped_at_200() {
        let dir = TempDir::new("search");
        // 每天 3 块，共 201 块匹配 → 应被截到 200 条
        let mut dates: Vec<String> = Vec::new();
        for month in 1..=12 {
            for day in 1..=28 {
                dates.push(format!("2026-{month:02}-{day:02}"));
            }
        }
        dates.truncate(67);
        for date in &dates {
            let content = "- KEY 1\n- key 2\n- Key 3";
            fs::write(dir.root().join(format!("{}.md", date.replace('-', "_"))), content).unwrap();
        }

        let hits = search(dir.root(), "key").unwrap();
        assert_eq!(hits.len(), 200);
        assert_eq!(hits[0].date, dates[66], "date 降序");
        assert!(hits.windows(2).all(|w| w[0].date >= w[1].date));

        assert!(search(dir.root(), "不存在的词").unwrap().is_empty());
        assert!(search(dir.root(), "").unwrap().is_empty());
    }
    #[test]
    fn two_saves_after_deleting_a_block_keep_attachments() {
        // 回归：第一次保存删掉中间块后，磁盘上的块序号整体前移。
        // 前端必须重新编号，否则第二次保存的 origIndex 会越界 / 错挂，
        // 导致 `id::` 被静默丢掉（rev 校验拦不住这种错位）。
        let dir = TempDir::new("save-twice");
        let date = "2026-09-17";
        let path = dir.root().join("2026_09_17.md");
        fs::write(&path, "- A\n- \n  id:: 2\n- C\n  id:: 3").unwrap();
        let r0 = read_entry(dir.root(), date).unwrap();

        // 第一次：删掉中间的空块（原索引 0 与 2）
        let first = vec![
            EditedBlock { orig_index: Some(0), text: "A".into(), soft_lines: vec![] },
            EditedBlock { orig_index: Some(2), text: "C".into(), soft_lines: vec![] },
        ];
        let rev1 = save_entry(&dir.app_data(), dir.root(), date, &first, &r0.rev, false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "- A\n- C\n  id:: 3");

        // 第二次：磁盘只剩 2 块，前端已重新编号为 0 与 1
        let second = vec![
            EditedBlock { orig_index: Some(0), text: "A 改过".into(), soft_lines: vec![] },
            EditedBlock { orig_index: Some(1), text: "C".into(), soft_lines: vec![] },
        ];
        save_entry(&dir.app_data(), dir.root(), date, &second, &rev1, false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "- A 改过\n- C\n  id:: 3");
    }

    #[test]
    fn out_of_range_index_is_rejected_without_touching_the_file() {
        let dir = TempDir::new("save-stale-index");
        let date = "2026-09-17";
        let path = dir.root().join("2026_09_17.md");
        let original = "- A\n  id:: 1\n- C\n  id:: 3";
        fs::write(&path, original).unwrap();
        let r = read_entry(dir.root(), date).unwrap();

        let stale = vec![
            EditedBlock { orig_index: Some(0), text: "A2".into(), soft_lines: vec![] },
            EditedBlock { orig_index: Some(7), text: "C".into(), soft_lines: vec![] },
        ];
        let err = save_entry(&dir.app_data(), dir.root(), date, &stale, &r.rev, false).unwrap_err();
        assert_eq!(err.code, "invalid", "越界索引必须是可见错误，不能静默当成新块");
        assert_eq!(fs::read_to_string(&path).unwrap(), original, "拒绝写入时文件必须原样");
        assert_eq!(snapshot_count(&dir.app_data(), date), 0, "拒绝写入不应产生快照");

        let leftovers: Vec<String> = fs::read_dir(dir.root())
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "不应残留临时文件: {leftovers:?}");
    }

    #[test]
    fn stale_rev_with_out_of_range_index_reports_conflict_not_invalid() {
        // 外部改动导致块变少 + 本地索引过期：必须报 conflict，让用户能选「重新加载」。
        // 报 invalid 会让用户失去唯一出路（切日期/关窗都会被拦）。
        let dir = TempDir::new("stale-index-conflict");
        let date = "2026-09-17";
        let path = dir.root().join("2026_09_17.md");
        fs::write(&path, "- A\n- B\n- C").unwrap();
        let stale_rev = read_entry(dir.root(), date).unwrap().rev; // 3 块时的 rev

        // 磁盘在别处被改短成 2 块
        fs::write(&path, "- A\n- B").unwrap();
        let shortened = fs::read_to_string(&path).unwrap();

        // 本地还拿着旧索引（第 2 块）与旧 rev
        let stale = vec![
            EditedBlock { orig_index: Some(0), text: "A2".into(), soft_lines: vec![] },
            EditedBlock { orig_index: Some(2), text: "C".into(), soft_lines: vec![] },
        ];
        let err = save_entry(&dir.app_data(), dir.root(), date, &stale, &stale_rev, false)
            .expect_err("必须报错");
        assert_eq!(err.code, "conflict", "过期 rev + 越界索引应优先报 conflict");
        assert_eq!(fs::read_to_string(&path).unwrap(), shortened, "报错时文件必须原样");

        // rev 一致却越界：这是前端 bug，强制覆盖也不能掩盖
        let cur_rev = read_entry(dir.root(), date).unwrap().rev;
        let err2 = save_entry(&dir.app_data(), dir.root(), date, &stale, &cur_rev, true)
            .expect_err("rev 一致时越界就是前端 bug");
        assert_eq!(err2.code, "invalid");
        assert_eq!(fs::read_to_string(&path).unwrap(), shortened);
    }

    #[test]
    fn pruning_keeps_new_snapshot_when_old_millisecond_names_exist() {
        // 回归：旧版本快照名是 13 位毫秒（1796796731000.md），新版本是 20 位纳秒。
        // 按字符串排序时新快照排在最前，会被当成「最旧」立刻删掉——等于没有快照。
        let dir = TempDir::new("prune-mixed");
        let date = "2026-09-17";
        let path = dir.root().join("2026_09_17.md");
        fs::write(&path, "- A").unwrap();

        let bdir = dir.app_data().join("backups").join(date);
        fs::create_dir_all(&bdir).unwrap();
        for i in 0..20u64 {
            fs::write(bdir.join(format!("{}.md", 1_796_796_731_000 + i)), "old").unwrap();
        }

        let cur_rev = read_entry(dir.root(), date).unwrap().rev;
        save_entry(&dir.app_data(), dir.root(), date, &blocks(&["B"]), &cur_rev, false).unwrap();

        let names: Vec<String> = fs::read_dir(&bdir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names.len(), 20, "应仍保留 20 份: {names:?}");
        assert!(
            names.iter().any(|n| n.len() == 20 + 1 + 8 + 3),
            "新快照被误删: {names:?}"
        );
        assert!(
            !names.iter().any(|n| n == "1796796731000.md"),
            "最旧的一份应被删除: {names:?}"
        );
    }

}
