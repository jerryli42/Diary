# 0004 — 仓库正式化与构建布局

## 背景

项目最初是会话产物：能跑，但没有 `.git`，没有忽略规则，构建配置里混着本机专用的绕行方案，
也没有任何记录说明这些绕行是「临时凑合」还是「有意保留」。结果是别人（以及三个月后的自己）
无法判断哪些配置可以改。

## 决策

1. **仓库正式化**：初始化 `.git`，并补齐三个约束文件。
   - `.gitignore`：`node_modules/`、`dist/`、`.vite/`、`src-tauri/target/`、`src-tauri/gen/schemas/`、日志与临时文件。
   - `.gitattributes`：默认 `* text=auto eol=lf`；`*.bat`/`*.cmd` 强制 `eol=crlf`；
     `*.ico`/`*.png`/`*.jpg` 标记 binary；两个 lock 文件 `-diff`。
   - `.editorconfig`：全局 UTF-8 + LF + 2 空格；`*.rs` 4 空格；`*.md` 关闭
     `trim_trailing_whitespace`（Markdown 行尾两个空格是软换行）；`*.bat` 用 CRLF。
2. **构建产物继续放 `D:\diary-target`**，由 `src-tauri/.cargo/config.toml` 的
   `[build] target-dir` 指定；本机的快捷方式直接指向该目录下的 release exe。
   CI 用 `CARGO_TARGET_DIR` 环境变量覆盖（见 ADR 0005）。
3. **`crate-type = ["rlib"]`**，不用 cdylib。
4. **`src-tauri/gen/schemas/` 不入库**。
5. **真实数据集成测试用 `DIARY_REAL_DIR` 门控**，未设置时回退到作者本机路径，都不存在就跳过。
6. **可移植性是明确的非目标**。

## 理由

**为什么 `D:\diary-target` 保留。** 这台机器上的安全软件（联想电脑管家/火绒）会拦截从
`C:\Users\lijun\Desktop\...` 启动的未签名 exe 去创建 WebView2 窗口，报
`WindowsError(0x8000FFFF)`；同一个 exe 放到 `D:\` 或 `%TEMP%` 下就能正常启动。
这不是代码问题，改代码解决不了。把它写进配置并在这里记录原因，比每次踩坑重新排查便宜。

**为什么 rlib 不是 cdylib。** 桌面端 exe 只需要静态链接 Rust 库；cdylib 在 Windows GNU 工具链
（mingw ld）上会因导出序号超过上限而链接失败。没有移动端目标，不需要 cdylib。

**为什么 `gen/schemas` 忽略。** tauri-build 每次构建都会重新生成这套 JSON schema
（`capabilities/default.json` 的 `$schema` 就指向它）。提交它只会制造无意义的 diff 和合并冲突。

**为什么真实数据测试要环境变量门控。** 原测试硬编码 `D:\Jerry Li's Notes`，换机器必红。
现在目录从 `DIARY_REAL_DIR` 读，未设置时回退到本机默认路径，两处都没有就跳过——
仓库因此可以在任何机器、任何 CI 上跑 `cargo test` 而不需要私人数据。
测试只把 `.md` 复制到临时目录操作，原始目录永远只读。

**为什么可移植性是非目标。** 这是个人 app，本机这套绕行方案必须优先保证能用。
但「不发布」这条已被 ADR 0005 推翻：项目现在有安装包与 Release，
所以 `target-dir` 这类本机配置一律用环境变量在 CI 侧覆盖，而不是删掉。

## 后果

- 新机器要跑起来，必须自己建 `D:\diary-target` 可写目录并改 `target-dir`，或者接受
  「exe 不能放在桌面目录运行」这个限制。README / `开发说明.md` 写清了怎么改。
- 仓库里的 `cargo test` 默认不验证真实数据（只有跳过提示）。要真验证，必须显式给
  `DIARY_REAL_DIR`，或在本机存在回退路径时自动生效。
- 启动脚本必须叫 `日记.bat`，不能叫 `start.bat`——`start` 是 cmd 内建命令，
  命名冲突后命令行敲 `start` 命中内建命令而不是脚本。（该脚本已在 ADR 0005 中删除，
  这条经验仍适用于任何 Windows 启动脚本。）
- `.bat` 文件必须以 CRLF 落盘（`.gitattributes` 已强制），脚本内部只用 ASCII，
  避免 cmd 代码页问题；中文只出现在 `.md` 文档里。
- 换机器时需要改：`src-tauri/.cargo/config.toml` 的 `target-dir`，以及
  `scripts/build.bat` / `scripts/dev.bat` 里的工具链环境变量。
