# 0005 — 开源协议、打包与分发

## 背景

项目此前只在本机可用：启动靠 `日记.bat`（因为安全软件拦截桌面目录下的未签名 exe），
`bundle.active = false`，没有协议文件、没有版本记录、没有 CI，也没有任何可分发的产物。
目标是把它变成一个「别人能下载、能装、能读源码」的公开项目。

## 决策

1. **协议：MIT**（`LICENSE`，`Cargo.toml` / `package.json` 的 `license` 字段同步）。
2. **打包：Tauri 官方 NSIS 每用户安装包**（`bundle.targets = ["nsis"]`，
   `installMode = "currentUser"`），装到 `%LOCALAPPDATA%\Programs\Diary`，
   不需要管理员权限，带开始菜单/桌面快捷方式与卸载项。
3. **同时提供便携版 zip**（单个 exe + LICENSE），给不想安装的人。
4. **构建与发布交给 GitHub Actions**：`ci.yml` 在 push/PR 上跑类型检查 + `cargo test` +
   `--no-bundle` 构建；`release.yml` 在 `v*` tag 上构建 NSIS 安装包、便携版 zip 和
   `SHA256SUMS.txt`，用 `softprops/action-gh-release` 发到 GitHub Release。
5. **删除 `日记.bat`**：启动入口改为安装包生成的快捷方式（本机见「后果」一节）。
6. **不做代码签名、不做自动更新**（第一版）。

## 理由

**为什么是 MIT。** 本项目是**从零重写**（ADR 0001），没有复制 Logseq 的任何代码，因此不继承
Logseq 的 AGPL-3.0；依赖（Tauri、React、serde）都是 MIT/Apache-2.0 系，MIT 与之兼容。
对一个「数据是你自己的、代码随便看」的个人工具，MIT 比 Apache-2.0 少一层专利条款负担，
比 copyleft 更符合「希望别人拿去改」的意图。

**为什么 NSIS 而不是 MSI。** NSIS 不需要 WiX/VS 工具链，安装包更小（约 2–3 MB），
`installMode = "currentUser"` 免 UAC，符合「个人工具、不碰系统」的定位。
MSI 需要额外的 WiX 下载与企业级部署场景，这里用不上。

**为什么把构建放进 CI。** 本机有两处不可移植的绕行（`D:\diary-target`、rsproxy 镜像）。
把 target-dir 放在仓库配置里、CI 用 `CARGO_TARGET_DIR` 覆盖，是唯一能同时满足
「本机能跑」和「CI 能跑」的做法（环境变量优先级高于配置文件）。镜像已移到
`$CARGO_HOME/config.toml`，仓库因此回到 crates.io，GitHub runner 不需要中国镜像。

**为什么不签名。** 代码签名证书是付费且需要实名的。不签名的代价是 SmartScreen 提示
「未知发布者」，用户点一次「仍要运行」即可。这比为一个个人项目维护证书便宜。

**为什么不做自动更新。** 自动更新需要签名密钥、更新端点和一套失败回滚策略，
对「一个月改一次」的项目是纯负债。发新 release 让用户自己下载即可。

## 后果

- **安装包在部分机器上可能被安全软件拦截**，需要把安装目录加入信任区。这是未签名应用的
  常态，不是 bug。README 的「常见问题」写了处理方式。
- **本机（作者机器）的情况更极端**：安全软件只放行 `%TEMP%` 和 `D:\diary-target` 这两个目录，
  `%LOCALAPPDATA%\Programs`、`D:\Diary`、`D:\Programs` 下的 exe 启动后都会在创建 WebView2
  时静默退出。因此本机的开始菜单/桌面快捷方式指向构建产物
  `D:\diary-target\release\diary.exe`，而不是安装目录；正式安装包仍按标准路径产出，
  等用户把 `%LOCALAPPDATA%\Programs\Diary` 加入信任区后即可正常使用。
- **本机无法产出 NSIS 安装包**：Tauri 需要下载 `nsis_tauri_utils.zip`（含 DLL），
  该文件被本机安全软件判为威胁并锁死（`NSIS_PATH` 只能跳过 NSIS 本体的下载，跳不过插件）。
  安装包由 CI 产出；本机只做 `--no-bundle` 构建与运行验证。
- **版本号有三处必须一致**：`src-tauri/tauri.conf.json`、`src-tauri/Cargo.toml`、
  `package.json`。`ci.yml` 里有一道检查，不一致会红。
- 发布流程：改三处版本号 → 更新 `CHANGELOG.md` → 提交 → `git tag vX.Y.Z && git push --tags`
  → Actions 自动出包并挂到 Release。
- 便携版依赖系统 WebView2 运行时（Win11 自带；Win10 需要装过 Edge/WebView2）。
