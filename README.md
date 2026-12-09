# 日记

一个从 Logseq 的日记功能里抽出来的独立 app：一天一页、一行一条、纯 Markdown。

## 启动

双击 `启动.bat`。

## 它做什么

- 打开就是今天，`←` `→` 翻日期，点日期开日历
- 每条以 `- ` 开头，`Enter` 新建一条，`Shift+Enter` 同一条内换行，行首 `Backspace` 并回上一条
- 全文搜索（`Ctrl+K`）
- `Ctrl+J` 回到今天
- 每日模板（设置里填，一行一条）
- 直接读写 `D:\Jerry Li's Notes\journals`

## 它不做什么

大纲缩进、折叠、双链、标签、TODO、query、块引用、普通页面、多图谱——都没有。

## 数据安全

**除你亲手编辑的那一条，文件其余字节保存后完全不变。**

- 属性行（`id:: ...`）、子块、`>` 引用、空行 → 归为「附件行」，编辑器里不显示，保存时原样回写
- 保存走原子写（临时文件 + rename）
- 每次保存前把旧文件快照到 `%APPDATA%\com.diary.app\backups\<日期>\`，保留最近 20 份

已用真实数据验证：`D:\Jerry Li's Notes\journals` 下 66 个文件、12387 字节，
解析后逐字节一致（`cargo test` 里的 `roundtrip_real_data` 集成测试）。

## 已知限制

从桌面目录启动会被安全软件拦截（`0x8000FFFF`），所以构建产物放在 `D:\diary-target`。
详见 `开发说明.md`。

## 代码结构

```
src/                    React 前端
  components/           块编辑器、日期栏、日历、搜索、设置
  api.ts                与 Rust 的命令接口
  dates.ts              日期工具
src-tauri/src/
  entry.rs              解析 / 渲染（round-trip 的核心）
  storage.rs            读写、快照、搜索
  settings.rs           设置持久化
  commands.rs           Tauri 命令
src-tauri/tests/
  roundtrip_real_data.rs 真实数据集成测试
scripts/
  verify_roundtrip.py   独立的只读校验脚本
```
