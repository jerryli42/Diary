# Rust ⇄ 前端 命令契约（v2）

本文件是前后端唯一的事实来源。任何一方改动命令名、参数、返回结构或错误码，
都必须先改这里。

## 错误

所有命令返回 `Result<T, AppError>`。`AppError` 序列化为：

```json
{ "code": "conflict", "message": "文件在别处被修改" }
```

| code | 含义 | 前端处理 |
|---|---|---|
| `conflict` | 写入时 `baseRev` 与磁盘当前 rev 不一致 | 显示冲突条，等用户选择 |
| `no_root` | 尚未设置日记文件夹 | 回到欢迎页 |
| `not_found` | 目标文件/目录不存在 | 提示 |
| `invalid` | 参数非法（日期格式、目录不是目录），或块索引与磁盘文件不同步且 rev 一致 | 提示 |
| `io` | 其他文件系统错误 | 提示 |

## 类型

```
Rev      = string
           缺失文件          → "absent"
           存在文件          → "<16 位小写 hex>:<字节长度>"（FNV-1a 64 位 + 长度）

Settings = { root: string | null, template: string }

EntryInfo = { date: string, path: string, mtimeMs: number }
            date 为 "YYYY-MM-DD"，列表按 date 升序

Block    = { origIndex: number, text: string, softLines: string[], hasAttachments: boolean }

EntryPayload = { entry: { blocks: Block[] }, rev: Rev, exists: boolean }

EditedBlock  = { origIndex?: number, text: string, softLines: string[] }

WriteResult  = { rev: Rev }

SearchHit    = { date: string, text: string }
```

## 命令

| 命令 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `get_settings` | — | `Settings` | 读不到时返回默认值，不报错 |
| `set_root` | `root: string` | `Settings` | 目录不存在 → `invalid` |
| `set_template` | `template: string` | `Settings` | |
| `list_entries` | — | `EntryInfo[]` | 只认 `YYYY_MM_DD.md` / `YYYY-MM-DD.md` |
| `read_entry` | `date: string` | `EntryPayload` | 文件不存在 → `exists=false`、`rev="absent"`、`blocks=[]` |
| `write_entry` | `date: string, blocks: EditedBlock[], baseRev: Rev, force: boolean` | `WriteResult` | 见下 |
| `search_entries` | `query: string` | `SearchHit[]` | 大小写不敏感，最多 200 条，date 降序 |

## write_entry 语义

1. 读磁盘当前内容并计算 `cur_rev`，同时算出 `revMismatch = baseRev !== cur_rev && !force`。
2. 用磁盘内容解析出 `Entry`，再用 `blocks` 渲染出新内容（保证附件行归属正确）。
   若某个 `origIndex` 越界（前端块索引与磁盘不同步）：
   - `revMismatch` 为真 → 返回 `conflict`（本地索引过期，用户仍可「重新加载」）；
   - 否则 → 返回 `invalid`（这是前端 bug，`force` 也不能掩盖）。
3. **若新内容与磁盘内容完全一致**：不写盘、不做快照，直接返回 `{ rev: cur_rev }`。
4. **若 `revMismatch`**：返回 `conflict`，不做任何写入。
5. 否则：快照旧文件 → 原子写（唯一临时名 + rename）→ 返回新 `rev`。

前端在 `conflict` 后只能二选一：重新加载（丢弃本地改动）或强制覆盖（`force=true`）。

## 不变量

- 未编辑的块与附件行逐字节回写。
- 写入过程中失败，磁盘上的原文件保持原样（临时文件会被清理）。
- 前端不直接访问文件系统，所有路径校验在 Rust 侧。
