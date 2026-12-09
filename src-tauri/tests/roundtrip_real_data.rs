//! 集成测试：用真实日记数据的副本，验证完整读写流程。
//!
//! 不触碰原始目录：测试会复制到临时目录操作。

use diary_lib::entry::{self, EditedBlock};
use std::fs;
use std::path::{Path, PathBuf};

fn real_journals_dir() -> Option<PathBuf> {
    let p = PathBuf::from(r"D:\Jerry Li's Notes\journals");
    if p.is_dir() { Some(p) } else { None }
}

fn temp_copy(src: &Path) -> PathBuf {
    let dst = std::env::temp_dir().join(format!(
        "diary-it-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dst).unwrap();
    for item in fs::read_dir(src).unwrap() {
        let item = item.unwrap();
        if item.path().extension().and_then(|e| e.to_str()) == Some("md") {
            fs::copy(item.path(), dst.join(item.file_name())).unwrap();
        }
    }
    dst
}

#[test]
fn every_real_file_roundtrips_byte_identically() {
    let Some(src) = real_journals_dir() else {
        eprintln!("跳过：未找到真实日记目录");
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

        // 模拟「打开后什么都不改就保存」
        let edited: Vec<EditedBlock> = parsed
            .blocks
            .iter()
            .map(|b| EditedBlock {
                orig_index: Some(b.orig_index),
                text: b.text.clone(),
                soft_lines: b.soft_lines.clone(),
            })
            .collect();
        let rendered = entry::render(&parsed, &edited);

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
        eprintln!("跳过：未找到真实日记目录");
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
            target = Some((path, text));
            break;
        }
    }

    let Some((path, original)) = target else {
        eprintln!("跳过：没有找到多块文件");
        return;
    };

    let parsed = entry::parse(&original);
    let mut edited: Vec<EditedBlock> = parsed
        .blocks
        .iter()
        .map(|b| EditedBlock {
            orig_index: Some(b.orig_index),
            text: b.text.clone(),
            soft_lines: b.soft_lines.clone(),
        })
        .collect();
    edited[0].text = "改过的第一条".to_string();

    let rendered = entry::render(&parsed, &edited);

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
