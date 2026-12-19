# 本机 CI 与稳定主线

当前先在 Foshan 完成 Windows x64 语言和宿主功能。功能或重构还没全部落地时，只跑受影响的局部测试组，不跑整仓脚本；下面的命令是最终验收入口。Windows 签收后再启动 Kiri Linux/Windows x86_64（自包含静态打包）、macOS 与移动平台验证。Kiri 容器验证视为对应目标平台真机验证，不再以物理设备/硬件真机作为必要条件。GitHub Actions 不承担日常验证。

```powershell
pwsh -NoProfile -File ./scripts/verify-main.ps1 -Jobs 6 -Stable
# Windows 功能与重构全部完成后，按最终签收需要启用深门禁。
pwsh -NoProfile -File ./scripts/verify-main.ps1 -Jobs 6 -Stable -Deep
# Windows 功能完成后才开始跨平台阶段。
pwsh -NoProfile -File ./scripts/verify-kiri.ps1 -Commit HEAD -Scope Stable -Jobs 4
```

先提交本地工作并确认干净工作树。Windows 从 MSVC 工作树构建与验证，稳定门禁同时运行自链接、显式 hosted、可恢复任务、真实 .NET 热更和跨进程 C 记录。需安装 .NET SDK 8 或更新版本；成功收据写入 Windows 用例清单目录。常规 Windows 稳定门禁只比对一轮 VM 与一轮原生用例；`-Deep` 才追加串行及重复回归。Kiri 从 Git 归档读取源码和脚本，不读取未提交改动、不挂载工作树或 Docker socket。首次准备固定 Rust 1.100.1 musl 镜像与 Cargo 依赖允许下载；缓存的是镜像和锁定依赖，不缓存跨提交的测试产物。依赖下载后断开容器网络，构建和测试离线，容器仍可运行回环测试及本地 Git 归档来源核验。

`Stable` 包含指定 Rust 工具包用例、静态 ELF 检查、原生/VM 基线字节对照、严格测试和逐个用例身份核验。日志与只在验证成功后写入的 `wang-local-ci/1` 结果位于 `build/local-ci/kiri/`。以退出码及 exact SHA 为准：缺文件、失败、native 不支持和非预期漏例一律阻止晋级。`-Scope Smoke` 只供迭代，不出稳定证据。`-Context` 可选择已授权的 Linux x86_64 Docker 上下文，默认是 Kiri。没有真实 Mac 时，不把 Linux 结果算作 macOS 证据。

## Windows 候选与 Cargo 并发

`verify-main.ps1 -Stable -Deep -CargoJobs 2 -Jobs 5` 是完整 Windows 阶段入口；无需在同一候选上先跑一遍没有 `-Deep` 的相同阶段。`-CargoJobs`（默认 2，范围 1–8）约束 Cargo 构建并发，`-Jobs` 独立控制 Wang 测试并发；两者都不是 Windows 进程生命周期的保证。正式运行仍应使用隔离工作树、独立目标目录和有界的 Windows Job。

`-Stable` 在运行库重建前后按候选提交中的 Git Blob 核对磁盘上的受跟踪 Windows FS 对象。在第一个 Cargo 阶段前，确认 HEAD 未变且没有受跟踪改动。如生成了不同的 Windows FS 目标对象，应先在单独工作树核验编译与对象，按正常流程提交新的候选，再运行门禁；不能把改变过输入的这次运行记为验收通过。这个检查不替代正式的发布双产物、MSI 或安装/回滚验收。

定向验证计划（不运行整仓门禁）：静态解析脚本，断言运行库与受跟踪文件检查都在首个 Cargo 调用前；核对四个直接 Cargo 调用的 `-j`，以及 Deep 子脚本继承、退出时恢复的 `CARGO_BUILD_JOBS`。后续可在临时工作树中用单独夹具覆盖相同 Blob、对象字节不同和其他受跟踪文件变更三种情形；后两者必须在首个 Cargo 标记前停止，不接触真实候选或 MSI。
