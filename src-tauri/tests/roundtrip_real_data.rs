//! 集成测试：用真实日记数据的副本，验证完整读写流程。
//!
//! 真实目录来源：环境变量 `DIARY_REAL_DIR`，未设置时回退到本机默认路径；
//! 两者都不存在则跳过（换机器、CI 上不会红）。
//! 不触碰原始目录：测试只复制到临时目录操作。

use diary_lib::entry::{self, EditedBlock};
use diary_lib::rev;
use diary_lib::storage;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 未设置 `DIARY_REAL_DIR` 时的回退路径（作者本机）。
const FALLBACK_REAL_DIR: &str = r"D:\Jerry Li's Notes\journals";

fn real_journals_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("DIARY_REAL_DIR") {
        let p = PathBuf::from(dir);
        if p.is_dir() {
            return Some(p);
        }
        eprintln!(
            "跳过：DIARY_REAL_DIR={} 不是目录",
            p.display()
        );
        return None;
    }
    let fallback = PathBuf::from(FALLBACK_REAL_DIR);
    if fallback.is_dir() {
        eprintln!("提示：未设置 DIARY_REAL_DIR，使用回退路径 {}", fallback.display());
        return Some(fallback);
    }
    eprintln!(
        "跳过：未设置 DIARY_REAL_DIR，且回退路径 {} 不存在",
        fallback.display()
    );
    None
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dst = std::env::temp_dir().join(format!(
        "diary-it-{}-{}-{tag}",
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dst).unwrap();
    dst
}

fn temp_copy(src: &Path) -> PathBuf {
    let dst = unique_temp_dir("copy");
    for item in fs::read_dir(src).unwrap() {
        let item = item.unwrap();
        if item.path().extension().and_then(|e| e.to_str()) == Some("md") {
            fs::copy(item.path(), dst.join(item.file_name())).unwrap();
        }
    }
    dst
}

/// 模拟「打开后什么都不改就保存」。
fn unchanged_edited(parsed: &entry::Entry) -> Vec<EditedBlock> {
    parsed
        .blocks
        .iter()
        .map(|b| EditedBlock {
            orig_index: Some(b.orig_index),
            text: b.text.clone(),
            soft_lines: b.soft_lines.clone(),
        })
        .collect()
}

#[test]
fn every_real_file_roundtrips_byte_identically() {
    let Some(src) = real_journals_dir() else {
        return;
    };
    let dir = temp_copy(&src);
    let mut checked = 0;

    for item in fs::read_dir(&dir).unwrap() {
        let path = item.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let original = fs::read_to_string(&path).unwrap();
        let parsed = entry::parse(&original);
        let rendered = entry::render(&parsed, &unchanged_edited(&parsed)).expect("索引正确的渲染不应失败");

        assert_eq!(
            rendered,
            original,
            "文件 {} 未能逐字节 round-trip",
            path.file_name().unwrap().to_string_lossy()
        );
        checked += 1;
    }

    assert!(checked > 0, "没有检查到任何文件");
    println!("已验证 {checked} 个真实文件，全部逐字节一致");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn editing_one_block_leaves_others_untouched() {
    let Some(src) = real_journals_dir() else {
        return;
    };
    let dir = temp_copy(&src);

    // 找一个多块文件
    let mut target = None;
    for item in fs::read_dir(&dir).unwrap() {
        let path = item.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        if entry::parse(&text).blocks.len() >= 2 {
            target = Some(text);
            break;
        }
    }

    let Some(original) = target else {
        eprintln!("跳过：没有找到多块文件");
        let _ = fs::remove_dir_all(&dir);
        return;
    };

    let parsed = entry::parse(&original);
    let mut edited = unchanged_edited(&parsed);
    edited[0].text = "改过的第一条".to_string();

    let rendered = entry::render(&parsed, &edited).expect("索引正确的渲染不应失败");

    // 逐行比对：只有第一块的首行变了
    let orig_lines: Vec<&str> = original.lines().collect();
    let new_lines: Vec<&str> = rendered.lines().collect();
    assert_eq!(orig_lines.len(), new_lines.len(), "行数不应变化");
    assert_eq!(new_lines[0], "- 改过的第一条");
    assert_eq!(
        &orig_lines[1..],
        &new_lines[1..],
        "除第一块外，其余内容必须逐字节不变"
    );

    println!("已验证：编辑单块不影响其余 {} 行", orig_lines.len() - 1);
    let _ = fs::remove_dir_all(&dir);
}

/// 走真实保存路径（`storage::save_entry`）：内容没变时必须一个字节都不动。
#[test]
fn saving_unchanged_real_file_is_byte_identical() {
    let Some(src) = real_journals_dir() else {
        return;
    };
    let dir = temp_copy(&src);
    let app_data = unique_temp_dir("appdata");

    let mut checked = 0;
    for item in fs::read_dir(&dir).unwrap() {
        let path = item.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let Some(date) = path.file_stem().and_then(|s| s.to_str()).map(|s| s.replace('_', "-"))
        else {
            continue;
        };
        if storage::file_name_for(&date).is_err() {
            continue; // 非日期文件不参与保存校验
        }
        let original = fs::read(&path).unwrap();

        let read = storage::read_entry(&dir, &date).unwrap();
        assert!(read.exists);
        assert_ne!(read.rev, rev::ABSENT);

        let edited = unchanged_edited(&read.entry);
        let new_rev =
            storage::save_entry(&app_data, &dir, &date, &edited, &read.rev, false).unwrap();

        assert_eq!(new_rev, read.rev, "{date} 无改动时 rev 不应变化");
        assert_eq!(
            fs::read(&path).unwrap(),
            original,
            "文件 {date} 保存后字节不一致"
        );
        checked += 1;
    }

    assert!(checked > 0, "没有检查到任何文件");
    assert!(
        !app_data.join("backups").exists(),
        "无改动时不应产生任何快照"
    );
    println!("已验证 {checked} 个真实文件经 save_entry 保存后逐字节一致");
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&app_data);
}
