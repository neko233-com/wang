# 交叉编译与发行产物 [implemented]

> 目标：同一份 Rust 源码，在 CI 上稳定产出 Windows / macOS / Linux 的可直接运行二进制；Linux 不依赖 glibc。
> 事实入口：`.github/workflows/release.yml`、`.cargo/config.toml`、`rust-toolchain.toml`、`scripts/install.ps1`、`scripts/install.sh`。

## 1. 发布矩阵

| 平台 | Rust target | 产物 | 运行时依赖 |
|---|---|---|---|
| Linux x86_64 | `x86_64-unknown-linux-musl` | `wang-<ver>-x86_64-unknown-linux-musl.tar.gz` | 无（静态 musl） |
| Linux arm64 | `aarch64-unknown-linux-musl` | `wang-<ver>-aarch64-unknown-linux-musl.tar.gz` | 无（静态 musl） |
| Windows x64 | `x86_64-pc-windows-msvc` | `wang-<ver>-x86_64-pc-windows-msvc.msi` | 系统 CRT |
| Windows ARM64 | `aarch64-pc-windows-msvc` | `wang-<ver>-aarch64-pc-windows-msvc.msi` | 系统 CRT；v0.1.1 起纳入矩阵 |
| macOS arm64 | `aarch64-apple-darwin` | `wang-<ver>-aarch64-apple-darwin.tar.gz` | 系统 libc |
| macOS x64 | `x86_64-apple-darwin` | `wang-<ver>-x86_64-apple-darwin.tar.gz` | 系统 libc |

Linux 选 musl 不是偏好，是发行约束：游戏后端机器、容器基础镜像、老旧发行版的 glibc 版本不可控，静态 musl 把“能不能跑”从环境问题变成拷贝问题。

## 2. 本机交叉检查

Windows 开发机可以先做类型检查，不产出 Linux 二进制：

```powershell
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
cargo check -p wang-cli --target x86_64-unknown-linux-musl
cargo check -p wang-cli --target aarch64-unknown-linux-musl
```

真正链接 Linux 产物推荐在 Linux / WSL / Docker 中：

```bash
cargo build --release -p wang-cli --target x86_64-unknown-linux-musl
file target/x86_64-unknown-linux-musl/release/wang   # statically linked / static-pie linked
```

arm64 Linux 用 [`cross`](https://github.com/cross-rs/cross)：

```bash
cargo install cross --locked
cross build --release -p wang-cli --target aarch64-unknown-linux-musl
```

CI 的 `release.yml` 已使用 `cross` 构建两个 musl target；本地不要求装 Docker。

## 3. 体积预算

- 单个 CLI 二进制（strip 后）不得超过 **8 MiB**，CI 会硬失败。当前 Windows release 实测 7.73 MiB（8,105,472 B，含内嵌 wasm、tungstenite + rustls/ring，以及 sha2/hmac/base64/hex/flate2/ureq 等平台库）。
- 安装器脚本本身不引入 HTTP / TLS / 异步运行时依赖；升级与下载交给 shell / PowerShell 脚本。语言内置 `ws` 为支持 `wss://` 使用 tungstenite + rustls(ring)，属运行时预算的一部分。
- 内嵌 `wang_wasm.wasm` 约 0.9 MiB，是当前二进制体积的主要固定成本。
- 变更后记录 `Get-Item target\release\wang.exe | Select-Object Length` 或 `ls -lh`，异常增长需要在 PR 说明。

## 4. 静态链接验证

CI 对 Linux 产物执行：

```bash
file dist/wang
```

`file` 应包含 `statically linked` 或 `static-pie linked`。不满足即失败，禁止用 glibc 产物代替。

## 5. 资产命名与安装器契约

- 命名固定为 `wang-<version>-<target>.msi`（Windows）或 `.tar.gz`（Unix）。
- Windows MSI 由 WiX v5 依据 `deploy/wang.msi.wxs` 生成，x64 与 ARM64 各一个；安装到 `C:\Languages\wang` 并追加系统 PATH。`install.ps1` 使用同一默认路径，用 `msiexec /a` 管理性解包到版本目录，保留 `-List` / `-Use` 回滚。
- Release 同时上传 `install.ps1`、`install.sh`、`SHA256SUMS`、`LICENSE`。
- 安装器按 target 选择资产，校验 `SHA256SUMS`，安装到 `versions/v<version>/` 后切换 `current`。
- 旧版本目录永不自动删除；`-Use` / `--use` 即回滚。

## 6. CI 与发布纪律

- `.github/workflows/release.yml` 由 tag `v*` 或手动 `workflow_dispatch` 触发。
- 工作流只创建 **draft release**；六个目标全部成功、SHA256 生成后才允许人工发布。`v0.1.0` 实际发布五个目标（无 Windows ARM64）；Windows ARM64 自下一版起纳入矩阵，未实跑前不得宣称已发布。
- 任一平台失败即整体失败；不得只发布可用平台。
- 发布前必须完成 `AGENTS.md` 的完整 checklist，尤其是三平台安装脚本实跑与官网下载验证。
- 已发布版本的资产不允许覆盖；回滚通过安装器切旧版本或撤回 release 后重打 tag。
