# 本机 CI 与稳定主线

NEKO233 上的 Windows x64 与 Kiri Linux x86_64 musl 是日常稳定门禁。只比较同一提交；Linux Docker 不代替 macOS/Darwin、ARM64、移动设备或引擎消费者。GitHub 的通用 CI 默认仅手动运行 Apple Silicon macOS，确有需要才选完整 `full`；编辑器打包无日常自动触发，发布保持独立授权。

```powershell
pwsh -NoProfile -File ./scripts/verify-main.ps1 -Jobs 6 -Stable
pwsh -NoProfile -File ./scripts/verify-kiri.ps1 -Commit HEAD -Scope Stable -Jobs 4
```

先提交本地工作并确认干净工作树。Windows 从 MSVC 工作树构建与验证，稳定门禁同时运行自链接、显式 hosted、可恢复任务、真实 .NET 热更和跨进程 C 记录。需安装 .NET SDK 8 或更新版本；成功收据写入 Windows 用例清单目录。Kiri 从 Git 归档读取源码和脚本，不读取未提交改动、不挂载工作树或 Docker socket。首次准备固定 Rust 1.100.1 musl 镜像与 Cargo 依赖允许下载；缓存的是镜像和锁定依赖，不缓存跨提交的测试产物。依赖下载后断开容器网络，构建和测试离线，容器仍可运行回环测试及本地 Git 归档来源核验。

`Stable` 包含指定 Rust 工具包用例、静态 ELF 检查、原生/VM 基线字节对照、严格测试和逐个用例身份核验。日志与只在验证成功后写入的 `wang-local-ci/1` 结果位于 `build/local-ci/kiri/`。以退出码及 exact SHA 为准：缺文件、失败、native 不支持和非预期漏例一律阻止晋级。`-Scope Smoke` 只供迭代，不出稳定证据。`-Context` 可选择已授权的 Linux x86_64 Docker 上下文，默认是 Kiri。没有真实 Mac 时，不把 Linux 结果算作 macOS 证据。
