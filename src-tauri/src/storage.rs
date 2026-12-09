//! 文件存储：读写条目、快照、目录扫描。所有路径操作都收口在这里。

use crate::entry;
use serde::Serialize;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct EntryInfo {
    pub date: String, // YYYY-MM-DD
    pub path: String,
    #[serde(rename = "mtimeMs")]
    pub mtime_ms: u64,
}

fn parse_file_name(name: &str) -> Option<String> {
    // 接受 YYYY_MM_DD.md 和 YYYY-MM-DD.md
    let stem = name.strip_suffix(".md")?;
    let parts: Vec<&str> = if stem.contains('_') {
        stem.split('_').collect()
    } else if stem.contains('-') {
        stem.split('-').collect()
    } else {
        return None;
    };
    if parts.len() != 3 {
        return None;
    }
    let (y, m, d) = (parts[0], parts[1], parts[2]);
    if y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    if !y.chars().all(|c| c.is_ascii_digit())
        || !m.chars().all(|c| c.is_ascii_digit())
        || !d.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let (mi, di): (u32, u32) = (m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&mi) || !(1..=31).contains(&di) {
        return None;
    }
    Some(format!("{}-{}-{}", y, m, d))
}

fn file_name_for(date: &str) -> String {
    format!("{}.md", date.replace('-', "_"))
}

fn mtime_ms(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn list_entries(root: &Path) -> Result<Vec<EntryInfo>, String> {
    let mut out = Vec::new();
    let rd = fs::read_dir(root).map_err(|e| format!("读取目录失败: {e}"))?;
    for item in rd {
        let item = item.map_err(|e| e.to_string())?;
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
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

pub fn read_entry(root: &Path, date: &str) -> Result<(entry::Entry, u64), String> {
    let path = root.join(file_name_for(date));
    if !path.exists() {
        // 新的一天：返回空条目，前端会套用模板
        return Ok((entry::parse(""), 0));
    }
    let content = fs::read_to_string(&path).map_err(|e| format!("读取 {date} 失败: {e}"))?;
    let mtime = mtime_ms(&path);
    Ok((entry::parse(&content), mtime))
}

/// 保存前把旧文件复制到备份目录，最多保留 20 份。
fn snapshot(app_data: &Path, root: &Path, date: &str) -> Result<(), String> {
    let src = root.join(file_name_for(date));
    if !src.exists() {
        return Ok(());
    }
    let dir = app_data.join("backups").join(date);
    fs::create_dir_all(&dir).map_err(|e| format!("创建备份目录失败: {e}"))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    fs::copy(&src, dir.join(format!("{stamp}.md"))).map_err(|e| format!("备份失败: {e}"))?;

    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok().map(|x| x.path()))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    if files.len() > 20 {
        for old in &files[..files.len() - 20] {
            let _ = fs::remove_file(old);
        }
    }
    Ok(())
}

/// 原子写入：先写临时文件，再 rename 覆盖。
pub fn write_entry(app_data: &Path, root: &Path, date: &str, content: &str) -> Result<u64, String> {
    snapshot(app_data, root, date)?;
    let path = root.join(file_name_for(date));
    let tmp = root.join(format!(".{date}.tmp"));
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("创建临时文件失败: {e}"))?;
        f.write_all(content.as_bytes()).map_err(|e| format!("写入失败: {e}"))?;
        f.sync_all().map_err(|e| format!("同步失败: {e}"))?;
    }
    fs::rename(&tmp, &path).map_err(|e| format!("替换文件失败: {e}"))?;
    Ok(mtime_ms(&path))
}

#[derive(Debug, Serialize)]
pub struct SearchHit {
    pub date: String,
    pub text: String,
}

/// 全量搜索：返回 (date, 块文本)。
pub fn search(root: &Path, query: &str) -> Result<Vec<SearchHit>, String> {
    let q = query.to_lowercase();
    let mut hits = Vec::new();
    if q.is_empty() {
        return Ok(hits);
    }
    for info in list_entries(root)? {
        let Ok(content) = fs::read_to_string(Path::new(&info.path)) else { continue };
        let e = entry::parse(&content);
        for block in &e.blocks {
            let mut text = block.text.clone();
            for l in &block.soft_lines {
                text.push('\n');
                text.push_str(l);
            }
            if text.to_lowercase().contains(&q) {
                hits.push(SearchHit { date: info.date.clone(), text });
            }
        }
    }
    hits.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn file_name_roundtrip() {
        assert_eq!(file_name_for("2026-09-17"), "2026_09_17.md");
    }
}
