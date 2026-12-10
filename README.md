# 日记 · Diary

> 极简桌面日记：一天一页，一行一条，纯 Markdown。

[![CI](https://github.com/jerryli42/Diary/actions/workflows/ci.yml/badge.svg)](https://github.com/jerryli42/Diary/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/jerryli42/Diary?include_prereleases&sort=semver)](https://github.com/jerryli42/Diary/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

把 [Logseq](https://logseq.com) 里「日记」那一小块单独抽出来做成的桌面 app：没有双链、没有大纲折叠、
没有标签和 TODO，只有「打开就能写」。日记就是你自己的文件夹里的 Markdown 文件，
随时能用任何编辑器打开，也能随时回 Logseq。

![界面示意：顶栏日期、块编辑器、状态栏](assets/screenshot.png)

## 下载与安装

到 [Releases](https://github.com/jerryli42/Diary/releases) 下载：

| 文件 | 说明 |
|---|---|
| `Diary_<版本>_x64-setup.exe` | 安装包。**每用户安装**，不需要管理员权限，装到 `%LOCALAPPDATA%\Programs\Diary`，自动创建开始菜单和桌面快捷方式，可从「应用和功能」卸载 |
| `Diary_<版本>_windows-x64_portable.zip` | 便携版。解压后直接双击 `Diary.exe`，不写注册表、不需要安装 |
| `SHA256SUMS.txt` | 校验和。`certutil -hashfile <文件> SHA256` 对比 |

要求：Windows 10 1803+ / Windows 11（需要 WebView2 运行时；Win11 与更新过的 Win10 已自带）。

首次启动会让你选一个存放日记的文件夹（可以就是 Logseq 的 `journals` 目录），之后记住选择。

> 本项目**未做代码签名**，SmartScreen 会提示「未知发布者」——点「更多信息 → 仍要运行」。
> 少数安全软件会拦截未签名 exe，把安装目录加入信任区即可（见[常见问题](#常见问题)）。

## 它做什么

- 打开就是今天；`←` `→` 翻日期，点日期开日历，`Ctrl+J` 回今天
- 每条以 `- ` 开头：`Enter` 新建一条，`Shift+Enter` 同一条内换行，行首 `Backspace` 并回上一条
  （被并入的那条若含 `id::`、子块或引用，则拒绝合并——避免把它们删掉）
- 全文搜索（`Ctrl+K`）
- 每日模板：只在当天文件还不存在时套用
- 编辑后 500ms 自动保存；失焦、切到后台、关窗时尽力保存

## 它不做什么

大纲缩进、折叠、双链、标签、TODO、query、块引用、普通页面、多图谱；
导入导出、云同步、移动端、自动更新——都没有。

## 为什么可以放心用

日记是不可再生的私人数据，所以这个 app 在「不弄坏文件」上比较偏执：

- **逐字节 round-trip**：除了你亲手编辑的那一条，文件其余字节保存后完全不变。
  `id::` 属性行、子块、`>` 引用、空行都归为「附件行」，编辑器里不显示，保存时原样回写。
- **格式固定**：`YYYY_MM_DD.md`、UTF-8 无 BOM、LF、末尾不加换行——和 Logseq 一致。
- **冲突不静默覆盖**：每次保存都带内容派生的版本令牌（rev）。文件在别处被改过时后端拒绝写入，
  弹冲突条让你选「重新加载（丢弃本地改动）」或「覆盖磁盘」。
- **索引不会错位**：写盘成功后按块重新编号；块索引与文件不同步时显式报错，绝不把属性行挂到别的块上。
- **原子写 + 快照**：同目录唯一临时名 → `rename`；覆盖前把旧文件快照到
  `%APPDATA%\com.diary.app\backups\<日期>\`，每个日期保留最近 20 份。
- **无改动不落盘**：内容没变就不写、不快照，连文件时间都不动。

**隐私**：完全离线。没有账号、没有遥测、没有网络请求，日记只存在你选的那个文件夹里。

## 从源码构建

前置：Node.js 20+、Rust（stable）、Windows 上需要 WebView2（系统自带）。

```bash
npm ci
npm run tauri:bundle     # = tauri build，产物在 src-tauri/target/release 与 bundle/nsis/
```

开发模式（前端热更新）：

```bash
npm run tauri:dev
```

只跑前端类型检查 + 打包：`npm run build`。

`src-tauri/.cargo/config.toml` 把构建产物目录写成了 `D:\diary-target`，这是作者本机的绕行方案
（某些安全软件会拦截从桌面目录启动的未签名 exe 创建 WebView2 窗口）。换机器请改这一行，
或用环境变量覆盖：`CARGO_TARGET_DIR=target npx tauri build`（CI 就是这么做的）。

## 测试

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

53 个测试：50 个单元测试 + 3 个真实数据集成测试。

集成测试从 `DIARY_REAL_DIR` 读一个日记目录，未设置时回退到作者本机路径，都不存在就跳过；
只把 `.md` 复制到临时目录操作，不写原目录。

```bash
DIARY_REAL_DIR="D:/path/to/journals" cargo test --manifest-path src-tauri/Cargo.toml
```

另有一个不依赖 Rust 的只读校验脚本（解析规则与 `entry.rs` 对齐）：

```bash
python scripts/verify_roundtrip.py "D:\path\to\journals"
```

## 项目结构

```
src/                        React 前端
  components/               块编辑器、日期栏、日历、搜索、设置、冲突条
  hooks/useSession.ts       载入 / 自动保存 / 冲突状态机
  api.ts                    命令封装 + ApiError（带 code）
src-tauri/src/
  entry.rs                  块解析 / 渲染（round-trip 的核心）
  storage.rs                读 / 写 / 快照 / 原子写 / 搜索
  rev.rs / error.rs         版本令牌 / 统一错误类型
  settings.rs / commands.rs 设置持久化 / 7 个 Tauri 命令
src-tauri/tests/            真实数据集成测试
scripts/                    构建脚本与只读校验脚本
assets/                     README 用的图片
.github/workflows/          CI 与 Release
```

技术栈：Tauri 2 + React 18 + TypeScript + Vite，Rust 侧只用 `serde`。

## 常见问题

**SmartScreen 报「未知发布者」**：发布包目前**没有代码签名**（受信任的签名证书需要 CA 签发，
个人项目走的是 [SignPath Foundation](https://signpath.org) 的申请流程）。点「更多信息 → 仍要运行」；
校验完整性请用 Release 里的 `SHA256SUMS.txt`。

**安全软件拦截 / 窗口起不来（`0x8000FFFF`）**：把安装目录（默认
`%LOCALAPPDATA%\Programs\Diary`）或便携版 exe 加入信任区。这个错误是 WebView2 被拦，
不是 app 崩溃。

**换电脑后怎么带走日记**：日记就是普通 Markdown 文件夹，复制过去，首次启动重新选一下目录即可。
设置和快照在 `%APPDATA%\com.diary.app`，不影响日记文件。

**误删了内容**：到 `%APPDATA%\com.diary.app\backups\<日期>\` 找最近一份快照，复制回日记目录并改名成
`YYYY_MM_DD.md`。没有恢复 UI，是手工操作。

## 协议

[MIT](LICENSE)。本项目是从零重写的独立实现，没有复制 Logseq（AGPL-3.0）的代码，
因此不继承其协议。
