# 日记

从 Logseq 日记功能里抽出来的极简桌面 app：一天一页、一行一条、纯 Markdown。
Tauri 2 + React 18 + TypeScript，直接读写 `journals/` 下的 `YYYY_MM_DD.md`。

## 启动

双击仓库根目录的 **`日记.bat`**，它运行 `D:\diary-target\release\diary.exe`。首次启动会让你选一个
存放日记的文件夹（可以是 Logseq 的 `journals` 目录），选择结果存在 `%APPDATA%\com.diary.app\settings.json`。

## 它做什么

- 打开就是今天；`←` `→` 翻日期，点日期开日历，`Ctrl+J` 回今天
- 每条以 `- ` 开头：`Enter` 新建一条，`Shift+Enter` 同一条内换行，行首 `Backspace` 并回上一条
  （被并入的那条若含 `id::`、子块或引用，则拒绝合并——避免把它们删掉）
- 全文搜索（`Ctrl+K`）：大小写不敏感，最多 200 条，按日期降序
- 每日模板：只在当天文件还不存在时套用，一行一条
- 编辑后 500ms 自动保存；失焦、切到后台、关窗时尽力保存

## 它不做什么

大纲缩进、折叠、双链、标签、TODO、query、块引用、普通页面、多图谱；
导入导出、云同步、移动端、安装包、自动更新——都没有。

## 数据安全

**除你亲手编辑的那一条，文件其余字节保存后完全不变。**

- 属性行（`id:: ...`）、子块、`>` 引用、空行都算「附件行」：编辑器里不显示，保存时逐字节回写
- 格式：`YYYY_MM_DD.md`、UTF-8 无 BOM、LF、文件末尾不加换行
- 每次保存都带版本令牌（rev）。磁盘文件在别处被改过时，后端返回 `code: "conflict"` 并拒绝写入，不会静默覆盖
  （外部改动导致块数变化、本地索引过期时同样优先报 `conflict`，让你可以「重新加载」）
- 内容没有实际变化时（无改动保存）不写盘、不做快照，连文件时间都不动
- 写入是原子的：同目录下唯一临时名 → `rename`；中途失败时磁盘上的原文件保持原样
- 覆盖前把旧文件快照到 `%APPDATA%\com.diary.app\backups\<YYYY-MM-DD>\`，每个日期只保留最近 20 份

冲突时前端只给两个选择：**「重新加载（丢弃本地改动）」** 或 **「覆盖磁盘」**（强制覆盖），没有自动合并。
有未保存的改动或未解决的冲突时，切换日期会被拦下，而不是默默丢掉你的编辑。

## 备份与恢复

**没有恢复 UI，恢复是手工操作。** 把 `%APPDATA%\com.diary.app\backups\<YYYY-MM-DD>\` 里的 `.md`
文件复制回你的 journals 目录，改名成 `YYYY_MM_DD.md` 覆盖当前版本即可。

快照文件名是 `<20 位纳秒时间戳>-<旧 rev 前 8 位>.md`，字典序即时间序，最后一份是最近一次覆盖前的版本。

## 构建

```bat
scripts\build.bat
```

等价于在仓库根目录跑 `npx tauri build --no-bundle`：先 `npm run build`（`tsc` + vite）把前端打进 exe，
产物固定落在 `D:\diary-target\release\diary.exe`。目标目录由 `src-tauri/.cargo/config.toml` 指定。

开发模式用 `scripts\dev.bat`（`npx tauri dev`，前端热更新）。前置条件：`npm install` 装过依赖，
Rust 用 GNU 工具链（环境变量见 `开发说明.md`）。

## 测试

```bash
cd src-tauri && cargo test
```

52 个测试：49 个单元测试 + 3 个真实数据集成测试。
集成测试从 `DIARY_REAL_DIR` 读目录，未设置时回退到 `D:\Jerry Li's Notes\journals`，两处都不存在就跳过；
只复制到临时目录操作，不碰原始文件。另有只读校验脚本：`python scripts\verify_roundtrip.py [目录]`。

## 已知限制

这台机器上的安全软件（联想电脑管家/火绒）会拦截从桌面目录启动的未签名 exe 创建 WebView2 窗口，
报 `WindowsError(0x8000FFFF)`；同一个 exe 放到 `D:\` 或 `%TEMP%` 下就能正常启动，所以构建产物
刻意放在 `D:\diary-target`。这是本机绕行方案，不是可移植性设计，详见 `docs/adr/0004-repo-and-build-layout.md`。

## 代码结构

```
src/                      React 前端
  components/             块编辑器、日期栏、日历、搜索、设置、冲突条
  hooks/useSession.ts     载入 / 自动保存 / 冲突状态机
  api.ts                  与 Rust 的命令接口（类型与错误码见 docs/api-contract.md）
src-tauri/src/
  entry.rs                块解析 / 渲染（round-trip 的核心）
  storage.rs              读 / 写 / 快照 / 原子写 / 搜索
  rev.rs / error.rs       版本令牌 / 统一错误类型（code + message）
  settings.rs / commands.rs  设置持久化 / 7 个 Tauri 命令
src-tauri/tests/          真实数据集成测试
docs/api-contract.md      前后端唯一契约
docs/adr/                 架构决策记录
scripts/                  build.bat / dev.bat / verify_roundtrip.py
```
