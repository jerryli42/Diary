//! 条目解析：把 Markdown 文件切成「块 + 附件行」，并保证 round-trip 安全。
//!
//! 设计原则：**无法确定语义的行，一律归为附件行原样保留**。
//! 宁可让用户看到一段不可编辑的内容，也不能在保存时改写它。

use crate::error::AppError;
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

    // 空内容（"" 或仅 "\n"）没有前言：否则 `split('\n')` 会留下一个空串，
    // 新建文件保存后会多出一个开头的空行。
    if !body.is_empty() {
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

/// 新增块（`origIndex` 缺失）的渲染。
///
/// 新增块没有原文可参照，统一用 `- ` 前缀：空块渲染为 `"- "`，
/// 不沿用裸 `-` 的历史写法（那是旧文件的既有字节，只对原有块有意义）。
fn render_new_block(text: &str, soft_lines: &[String]) -> Vec<String> {
    let mut out = vec![format!("- {text}")];
    for line in soft_lines {
        if line.is_empty() {
            out.push("  ".to_string());
        } else {
            out.push(format!("  {line}"));
        }
    }
    out
}

/// 把编辑后的块序列渲染成文件内容。
///
/// - 带 `origIndex` 的块沿用原块的附件行与空块前缀；
/// - 不带 `origIndex` 的是新增块，按 `render_new_block` 渲染；
/// - 原文件中未出现在提交列表里的块视为被用户删除。
///
/// `origIndex` 越界说明前端的块序号与磁盘内容不同步（例如合并/删除块后没有重新编号）。
/// 这种情况必须显式报错：如果退化成「当成新块渲染」，该块的属性行、子块、引用会被
/// 静默丢弃，而这是本项目最不可接受的失败方式。
pub fn render(entry: &Entry, edited: &[EditedBlock]) -> Result<String, AppError> {
    let mut lines: Vec<String> = Vec::new();
    lines.extend(entry.preamble.iter().cloned());

    for item in edited {
        match item.orig_index {
            Some(index) => {
                let block = entry.blocks.get(index).ok_or_else(|| {
                    AppError::invalid(format!(
                        "块序号越界：提交了第 {index} 块，但磁盘上只有 {} 块。\
                         前端块索引与文件不同步，拒绝写入以免丢失属性行/子块。",
                        entry.blocks.len()
                    ))
                })?;
                lines.extend(block.render(&item.text, &item.soft_lines));
            }
            None => lines.extend(render_new_block(&item.text, &item.soft_lines)),
        }
    }

    let mut out = lines.join("\n");
    if entry.trailing_newline {
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试里绝大多数用例都是「索引正确」的场景，统一在这里 unwrap。
    fn render_ok(entry: &Entry, edited: &[EditedBlock]) -> String {
        render(entry, edited).expect("索引正确的渲染不应失败")
    }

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
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn preserves_property_line() {
        let src = "- Change，应该改变现状。\n  id:: 68fb6855-908d-4801-ae7f-2a78a4666817";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert!(e.blocks[0].soft_lines.is_empty());
        assert_eq!(e.blocks[0].attachments.len(), 1);
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn preserves_quote_line() {
        let src = "- 关于成功。\n- 王小波曾经说过\n  > *我活在世上*。";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 2);
        assert_eq!(e.blocks[1].attachments.len(), 1);
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn preserves_sub_blocks() {
        let src = "- 父块\n  - 子块\n  - 子块2";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert_eq!(e.blocks[0].attachments.len(), 2);
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn no_trailing_newline_roundtrip() {
        let src = "- 只有一条";
        let e = parse(src);
        assert!(!e.trailing_newline);
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn trailing_newline_roundtrip() {
        let src = "- 只有一条\n";
        let e = parse(src);
        assert!(e.trailing_newline);
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn empty_edited_list_deletes_all_blocks() {
        let e = parse("- A\n- B");
        assert_eq!(render_ok(&e, &[]), "");
    }

    #[test]
    fn edit_only_changes_target_block() {
        let src = "- A\n- B\n- C";
        let e = parse(src);
        let mut edited = edited_from(&e);
        edited[1].text = "B 改过了".into();
        assert_eq!(render_ok(&e, &edited), "- A\n- B 改过了\n- C");
    }

    #[test]
    fn soft_line_roundtrip() {
        let src = "- 第一行\n  第二行\n  第三行";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert_eq!(e.blocks[0].soft_lines, vec!["第二行", "第三行"]);
        assert!(e.blocks[0].attachments.is_empty());
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn add_new_block_keeps_existing_attachments() {
        let src = "- A\n  id:: 123";
        let e = parse(src);
        let mut edited = edited_from(&e);
        edited.push(EditedBlock { orig_index: None, text: "新块".into(), soft_lines: vec![] });
        assert_eq!(render_ok(&e, &edited), "- A\n  id:: 123\n- 新块");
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
        assert_eq!(render_ok(&e, &edited), "- B");
    }

    #[test]
    fn empty_file() {
        let e = parse("");
        assert!(e.blocks.is_empty());
        assert_eq!(render_ok(&e, &edited_from(&e)), "");
    }

    #[test]
    fn bare_dash_block_roundtrip() {
        let src = "-";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn empty_text_block_roundtrip() {
        let src = "- ";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 1);
        assert_eq!(e.blocks[0].text, "");
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn blank_line_between_blocks_is_preserved() {
        let src = "- A\n\n- B";
        let e = parse(src);
        assert_eq!(e.blocks.len(), 2);
        assert_eq!(e.blocks[0].attachments, vec![""]);
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }

    #[test]
    fn new_empty_block_renders_dash_space() {
        let e = parse("");
        let edited = vec![EditedBlock { orig_index: None, text: String::new(), soft_lines: vec![] }];
        assert_eq!(render_ok(&e, &edited), "- ");
    }

    #[test]
    fn new_block_with_soft_lines() {
        let e = parse("- A");
        let mut edited = edited_from(&e);
        edited.push(EditedBlock {
            orig_index: None,
            text: "新块".into(),
            soft_lines: vec!["第二行".into(), String::new(), "第四行".into()],
        });
        assert_eq!(render_ok(&e, &edited), "- A\n- 新块\n  第二行\n  \n  第四行");
    }

    #[test]
    fn deleting_all_blocks_keeps_preamble() {
        let src = "随便一段前言\n- A\n- B";
        let e = parse(src);
        assert_eq!(e.preamble, vec!["随便一段前言"]);
        assert_eq!(render_ok(&e, &[]), "随便一段前言");
    }

    #[test]
    fn leading_blank_line_before_first_block_is_preserved() {
        let src = "\n- A";
        let e = parse(src);
        assert_eq!(e.preamble, vec![""]);
        assert_eq!(render_ok(&e, &edited_from(&e)), src);
    }
    #[test]
    fn out_of_range_orig_index_is_an_error_not_a_new_block() {
        // 前端合并/删除块后若没有重新编号，origIndex 会越界。
        // 必须报错：静默当成新块渲染会把该块的 id:: / 子块丢掉。
        let e = parse("- A\n  id:: 1\n- C\n  id:: 3");
        let edited = vec![
            EditedBlock { orig_index: Some(0), text: "A".into(), soft_lines: vec![] },
            EditedBlock { orig_index: Some(5), text: "C".into(), soft_lines: vec![] },
        ];
        let err = render(&e, &edited).expect_err("越界索引必须报错");
        assert_eq!(err.code, crate::error::INVALID);
    }

    #[test]
    fn merged_block_keeps_attachment_of_remaining_block() {
        // 删除中间块后，前端应重新编号；这里验证编号正确时附件行仍跟着原块。
        let src = "- A\n- \n  id:: 2\n- C\n  id:: 3";
        let e = parse(src);
        // 删掉中间的块 1，剩下块 0 与块 2
        let edited = vec![
            EditedBlock { orig_index: Some(0), text: "A".into(), soft_lines: vec![] },
            EditedBlock { orig_index: Some(2), text: "C".into(), soft_lines: vec![] },
        ];
        assert_eq!(render(&e, &edited).unwrap(), "- A\n- C\n  id:: 3");
    }

}
