# GitHub 打包发布

桌面版从 1.0.4 起使用公开仓库 `MaoLikeQvQ/MQTV-Desktop` 的 GitHub Releases 检查更新。客户端只检查版本，并在用户点击“下载新版”后使用系统浏览器打开安装包，不自动安装。资源订阅与网盘授权继续使用现有后台。

## 更新清单

固定检查地址：

```text
https://github.com/MaoLikeQvQ/MQTV-Desktop/releases/latest/download/desktop-update.json
```

仓库中的 `releases/desktop-update.json` 与同名 Release 附件保持一致：

- `schemaVersion` 固定为 `1`，`packageName` 固定为 `com.maolike.mqtv.desktop`。
- `versionName` 对应 Tauri/Cargo/npm 版本，`versionCode` 对应原生 `APP_BUILD`，发布时同步递增。
- `notes` 是客户端展示的纯文本说明。
- `packages` 按 `platform`（`macos` / `windows`）与 `arch`（`arm64` / `x64` / `ia32`）匹配，每组最多一个安装包；可选 `minOsVersion` 按点分数字比较。
- `downloadUrl` 仅接受本仓库 `/releases/download/v<versionName>/<附件名>` 的 HTTPS 地址。macOS 安装包为 `.dmg` / `.pkg`，Windows 为 `.exe` / `.msi`，不接受其他仓库、凭证或附加查询参数。

构建号不高于本机、没有匹配架构或系统版本不符合要求时返回无适用更新。清单损坏或下载地址错误时报告检查失败，不回退其他更新服务器。只有 Latest 正式 Release 进入此渠道，草稿和预发布不作为此地址的更新入口。

## 发布步骤

1. 同步修改 `package.json`、`package-lock.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、Cargo 锁定版本与 `APP_BUILD`；准备清单与对应版本说明。
2. 运行前端测试、Rust 工作区测试、前端构建和随包 Python 验证。前端测试排除本地打包副本：`npx vitest run frontend/tests --exclude 'src-tauri/target/**'`。
3. 在独立的打包快照中准备目标平台 Python 运行时。macOS ARM64 使用本机 Tauri 构建；Windows x64 可以使用既有 `cargo-xwin`、LLVM 和 NSIS 交叉构建，不能据此声称 Windows 实机运行通过。
4. 按 [固定签名要求](development.md#打包签名要求) 核验实际产物，记录签名及目标平台验证情况。核对应用版本、架构、随包运行时、镜像完整性和 SHA-256。
5. 仅提交本次改动，推送对应源码与 `v<版本号>` 标签。创建标题为“应用名 + 空格 + 版本号”的草稿 Release，上传实际安装包、`desktop-update.json` 与 `SHA256SUMS.txt`，核验附件摘要及源码提交。
6. 发布并设为 Latest 后，匿名请求固定清单地址，检查清单和附件均可公开下载，确认不同平台匹配结果；不要把上传成功当成安装或播放验证。

发布版本只列出实际生成并核验的安装包。追加其他平台包时，先上传包，再更新清单；不要用同名附件覆盖不同源码构建。

## 旧客户端迁移

1.0.3 等旧客户端仍使用 tvadmin 更新接口，不会因 GitHub 发布新清单而自动切换。用户需要先手动安装 1.0.4，之后的版本检查才走 GitHub。本次迁移不修改 tvadmin 服务或历史发行。
