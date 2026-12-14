# wang-mac 平台验收 [partial]

Windows 主机已用 Zig 0.14.1 和 Rust stable 检查 aarch64-apple-darwin、构建 x86_64-unknown-linux-musl，file 显示静态 x86-64 ELF。它们不是实机运行结果。SSH 已认证，远端首次执行因缺少 pwsh 返回 127，并非密码错误。支持携带临时运行时，Mac 和 Kiri 仍需实测。

## 从 Windows 发起

使用已启用 MSVC 的 PowerShell 7.4+、Rust MSVC stable、Git、tar、OpenSSH。SSH 别名 wang-mac 应已配置，先通过可信渠道核对主机指纹。只在系统 SSH 交互提示输入密码；脚本不接收密码参数，不修改 SSH 配置。Mac 端需要 ~/Desktop/C测试代码 目录、pwsh 7.5+（或使用临时运行时）、Rust stable、Xcode 命令行工具、Go、可直接运行 TypeScript 的 Node和可用的 Docker Kiri context。

```powershell
rustup target add x86_64-unknown-linux-musl aarch64-apple-darwin
pwsh -NoProfile -File scripts/verify-wang-mac.ps1 -ZigPath (Get-Command zig).Source -PackageOnly
pwsh -NoProfile -File scripts/verify-wang-mac.ps1 -ZigPath (Get-Command zig).Source
```

已有目标 C 工具链可省略 -ZigPath。-PackageOnly 只构建和打包，不会连接服务器。使用独立已核验的 known_hosts 文件时同时传 -KnownHosts 和 -Fingerprint。包装器固定严格检查。Rust 交叉编译使用脚本内的 cc-rs 适配器，Zig 的目标名不能直接用 Rust 三元组替代。

### Mac 未安装 PowerShell 时

可在 Windows 准备 [PowerShell 7.7.1 官方 macOS ARM64 压缩包](https://github.com/PowerShell/PowerShell/releases/tag/v7.7.1)，传给 `-MacPowerShellArchive`。仅支持对应的 `powershell-7.7.1-osx-arm64.tar.gz`，传输前和解压前分别比对固定的 SHA-256。启动阶段只用 macOS 自带工具在新建的本次目录中展开运行时，验证工作仍在 pwsh 中执行。客户端以 `-l solarisneko` 指定本次连接账号，不写 SSH 配置。启动前若失败，按报告中的唯一目录名人工核实残留，不要清空父目录。

```powershell
pwsh -NoProfile -File scripts/verify-wang-mac.ps1 -ZigPath (Get-Command zig).Source -MacPowerShellArchive ./build/powershell-7.7.1-osx-arm64.tar.gz
```

1. 在 build/wang-随机值 下查看 cargo.log 和 files.txt，确认只传工作区编译、样例与测试需要的源文件、配置、库索引、资源及 Linux CLI。打包使用工作树，含未提交源码，不含 .git、Windows 编译目录或库仓库。远端比对 SHA-256 后解包。
2. 仅在约定父目录创建本次唯一目录。Kiri 用 `docker --context kiri` 独立验证 Linux x86_64、静态产物、脚本、hello 和全仓解释器；不切换默认引擎。若 Linux 门禁失败，单独记录后继续原生验证。
3. macOS 先确认 Darwin arm64。编译当前代码、运行 Rust 工作区、全仓 VM、串并行向量、脚本冒烟、wanglib、Cranelift 输出对拍、严格 native。任一门禁失败不算全绿，包括 unsupported；Docker 不替代 Darwin。 最后以原生 Release CLI 重跑五组引擎基准；结果带回本机同一报告目录的 samples.json、summary.csv、comparison.svg。
4. 查看本机报告目录下的 platform.log 和 status.txt。检查各 gate、退出码及 Cleaned 标记。清理前校验目录路径、所有者和 inode。仅清理本次目录、容器以及本次拉取且标识未变化的镜像；不执行全局清理。意外断网、终止等情况必须人工复核残留。

Windows/Linux/macOS CI 同步加入[脚本冒烟](../scripts/script-smoke.ps1)，macOS 另跑全仓 VM。此处没有代替 macOS Intel、发布安装验证或六目标分发矩阵。
