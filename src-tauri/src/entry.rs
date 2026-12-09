//! 条目解析：把 Markdown 文件切成「块 + 附件行」，并保证 round-trip 安全。
//!
//! 设计原则：**无法确定语义的行，一律归为附件行原样保留**。
//! 宁可让用户看到一段不可编辑的内容，也不能在保存时改写它。

use serde::Serialize;

/// 一个可编辑的块。
#[derive(Debug, Clone, Serialize)]
pub struct Block {
    /// 在文件中的原始序号，前端保存时用它找回附件行。
    #[serde(rename = "origIndex")]
    pub orig_index: usize,
    /// 块首行去掉 `- ` 之后的文本。
    pub text: String,
    /// 块内软换行的各行（已去掉 2 空格缩进）。
    #[serde(rename = "softLines")]
    pub soft_lines: Vec<String>,
    /// 原样保留、不展示的行（属性、子块、引用、空行……）。
    #[serde(skip)]
    pub attachments: Vec<String>,
    /// 是否有被隐藏、不可编辑的行。前端用它显示提示。
    #[serde(rename = "hasAttachments")]
    pub has_attachments: bool,
    /// 原行的前缀，`"- "` 或 `"-"`，用于空块 round-trip。
    #[serde(skip)]
    pub prefix: String,
}

impl Block {
    fn new(orig_index: usize, line: &str) -> Self {
        let (prefix, text) = if let Some(rest) = line.strip_prefix("- ") {
            ("- ".to_string(), rest.to_string())
        } else {
            ("-".to_string(), String::new())
        };
        Self {
            orig_index,
            text,
            soft_lines: Vec::new(),
            attachments: Vec::new(),
            has_attachments: false,
            prefix,
        }
    }

    /// 渲染回 Markdown 行。
    ///
    /// 只有「原文就是裸 `-`、且用户没有改动」时才保持裸 `-`；
    /// 一旦有内容或软换行，统一用 `- ` 前缀。
    pub fn render(&self, text: &str, soft_lines: &[String]) -> Vec<String> {
        let mut out = Vec::new();
        if text.is_empty() && soft_lines.is_empty() && self.prefix == "-" {
            out.push("-".to_string());
        } else {
            out.push(format!("- {}", text));
            for line in soft_lines {
                if line.is_empty() {
                    out.push("  ".to_string());
                } else {
                    out.push(format!("  {}", line));
                }
            }
        }
        out.extend(self.attachments.iter().cloned());
        out
    }
}

/// 整个条目。
#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub blocks: Vec<Block>,
    /// 文件开头、第一个块之前的原样行（极少见，但必须保留）。
    #[serde(skip)]
    pub preamble: Vec<String>,
    /// 文件末尾是否有换行。
    #[serde(skip)]
    pub trailing_newline: bool,
}

fn is_block_start(line: &str) -> bool {
    line == "-" || line.starts_with("- ")
}

/// Logseq 属性行：`  key:: value`，key 由字母数字下划线连字符组成。
fn is_property_line(trimmed: &str) -> bool {
    let Some(idx) = trimmed.find("::") else { return false };
    if idx == 0 {
        return false;
    }
    let key = &trimmed[..idx];
    key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// 判断块内的一行是「软换行」还是「附件」。
fn is_soft_line(line: &str) -> bool {
    if !line.starts_with("  ") {
        return false;
    }
    let trimmed = line.trim_start();
    if trimmed.is_empty() {
        return false;
    }
    // 子块、引用块、属性行都原样保留，不当作可编辑文本
    if trimmed.starts_with("- ") || trimmed == "-" || trimmed.starts_with('>') {
        return false;
    }
    if is_property_line(trimmed) {
        return false;
    }
    true
}

/// 解析一个条目文件。
pub fn parse(content: &str) -> Entry {
    let trailing_newline = content.ends_with('\n');
    let body = content.strip_suffix('\n').unwrap_or(content);

    let mut blocks: Vec<Block> = Vec::new();
    let mut preamble: Vec<String> = Vec::new();
    // 一旦遇到附件行，后续的缩进行不再当作软换行，避免打乱顺序
    let mut soft_open = false;

    for line in body.split('\n') {
        if is_block_start(line) {
            let idx = blocks.len();
            blocks.push(Block::new(idx, line));
            soft_open = true;
        } else if let Some(current) = blocks.last_mut() {
            if soft_open && is_soft_line(line) {
                current.soft_lines.push(line[2..].to_string());
            } else {
                if !line.trim().is_empty() {
                    soft_open = false;
                }
                current.attachments.push(line.to_string());
                if !line.trim().is_empty() {
                    current.has_attachments = true;
                }
            }
        } else {
            preamble.push(line.to_string());
        }
    }

    Entry { blocks, preamble, trailing_newline }
}

/// 前端提交的块。
#[derive(Debug, Clone, serde::Deserialize)]
pub struct EditedBlock {
    #[serde(default, rename = "origIndex")]
    pub orig_index: Option<usize>,
    #[serde(default)]
    pub text: String,
    #[serde(default, rename = "softLines")]
    pub soft_lines: Vec<String>,
}

/// 把编辑后的块序列渲染成文件内容。
///
/// - 带 `origIndex` 的块沿用原块的附件行与空块前缀；
/// - 不带 `origIndex` 的是新增块；
/// - 原文件中未出现在提交列表里的块视为被用户删除。
pub fn render(entry: &Entry, edited: &[EditedBlock]) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.extend(entry.preamble.iter().cloned());

    for item in edited {
        match item.orig_index.and_then(|i| entry.blocks.get(i)) {
            Some(block) => lines.extend(block.render(&item.text, &item.soft_lines)),
            None => {
                let fresh = Block::new(usize::MAX, "- ");
                lines.extend(fresh.render(&item.text, &item.soft_lines));
            }
        }
    }

    let mut out = lines.join("\n");
    if entry.trailing_newline {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited_from(entry: &Entry) -> Vec<EditedBlock> {
        entry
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
    fn plain_blocks() {
        let src = "- 第一条\n- 第二条\n- 第三条";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 3);
        assert_eq!(e.blocks[0].text, "第一条");
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn preserves_property_line() {
        let src = "- Change，应该改变现状。\n  id:: 68fb6855-908d-4801-ae7f-2a78a4666817";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert!(e.blocks[0].soft_lines.is_empty());
        assert_eq!(e.blocks[0].attachments.len(), 1);
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn preserves_quote_line() {
        let src = "- 关于成功。\n- 王小波曾经说过\n  > *我活在世上*。";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 2);
        assert_eq!(e.blocks[1].attachments.len(), 1);
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn preserves_sub_blocks() {
        let src = "- 父块\n  - 子块\n  - 子块2";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert_eq!(e.blocks[0].attachments.len(), 2);
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn no_trailing_newline_roundtrip() {
        let src = "- 只有一条";
        let e = parse(src);
        assert!(!e.trailing_newline);
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn trailing_newline_roundtrip() {
        let src = "- 只有一条\n";
        let e = parse(src);
        assert!(e.trailing_newline);
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn empty_edited_list_deletes_all_blocks() {
        let e = parse("- A\n- B");
        assert_eq!(render(&e, &[]), "");
    }

    #[test]
    fn edit_only_changes_target_block() {
        let src = "- A\n- B\n- C";
        let e = parse(src);
        let mut edited = edited_from(&e);
        edited[1].text = "B 改过了".into();
        assert_eq!(render(&e, &edited), "- A\n- B 改过了\n- C");
    }

    #[test]
    fn soft_line_roundtrip() {
        let src = "- 第一行\n  第二行\n  第三行";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert_eq!(e.blocks[0].soft_lines, vec!["第二行", "第三行"]);
        assert!(e.blocks[0].attachments.is_empty());
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn add_new_block_keeps_existing_attachments() {
        let src = "- A\n  id:: 123";
        let e = parse(src);
        let mut edited = edited_from(&e);
        edited.push(EditedBlock { orig_index: None, text: "新块".into(), soft_lines: vec![] });
        assert_eq!(render(&e, &edited), "- A\n  id:: 123\n- 新块");
    }

    #[test]
    fn delete_block_drops_its_attachments() {
        let src = "- A\n  id:: 123\n- B";
        let e = parse(src);
        let edited = vec![EditedBlock {
            orig_index: Some(1),
            text: "B".into(),
            soft_lines: vec![],
        }];
        assert_eq!(render(&e, &edited), "- B");
    }

    #[test]
    fn empty_file() {
        let e = parse("");
        assert!(e.blocks.is_empty());
        assert_eq!(render(&e, &edited_from(&e)), "");
    }

    #[test]
    fn bare_dash_block_roundtrip() {
        let src = "-";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn empty_text_block_roundtrip() {
        let src = "- ";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert_eq!(e.blocks[0].text, "");
        assert_eq!(render(&e, &edited_from(&e)), src);
    }

    #[test]
    fn blank_line_between_blocks_is_preserved() {
        let src = "- A\n\n- B";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 2);
        assert_eq!(e.blocks[0].attachments, vec![""]);
        assert_eq!(render(&e, &edited_from(&e)), src);
    }
}
