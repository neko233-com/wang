# W100 Windows 局部验收

Foshan / Windows x64。基线 `84b939b22907c78ee00320d75a58c36b93a6f402`；实际受检 Core 源码 `c76302bf5cbff79abb7bdfd0a25dd34189fc757a`、树 `78ba93034d93cf2690b106bbf891756e2b293c1c`。局部 Wang 工具测试复用 W99 已验证 CLI，独立来源 `8d164b6068244943f867c7dfb93208f4ddc660d7` 的六个文件与集成候选逐个 Git blob 一致，不用旧 CLI 证明 W100 Task 行为。

## 受检任务

- 普通 VM 的本地 `Task.Join(task)` 与任务句柄方法 `task.Await()` 复用既有 `task.Join()` Bool 挂起路径。必须是受检 Task 名义类型、相同的局部任务参数、受支持的原两步函数形状；动态接收者、未识别的调用、携带其他状态的函数并未获得挂起资格。执行通过静态写法成功后只交付一次，以及方法写法收到目标取消后只交付一次；同跑原 `task.Join()` 的 worker 释放与交接作为对照。不是 Win64 原生或 archive/watch/宿主的测试。
- 私有 `i32` 候选在首次任务体完成时暂存，可跨越子任务退出；只有最终成功才能与状态原子发布。最后退出的子任务不覆盖候选；取消或子任务失败不保留结果，重复完成不补写早先无值的状态。真实运行三项私有 Core 测试。尚无面向 Wang 的类型化返回、真实调度生产者或新的 ABI；这些没有进入整项关闭计数。
- 合计六个隔离 Core libtest 进程，各只运行对应一项，均真实退出 0、两流 EOF 且空 stderr、自然归零。收据 `D3C536B55740041F7DC9FF43518191AF67412519E8C73B1F60B56E3D8951E3F2`。一次本机离线锁定 Core 编译得到冻结测试程序 `AE2E2B335D26A5CA166FAC96EE83216E63876BC85ACF8B186964B2EBEAB084C1`；编译根真实退出 0、双流 EOF，唯一确认所属的 MSVC 辅助进程另外回收，不计自然退出，编译收据 `F8CEEB0D7407EA4C1FFE924D7990E9625709321B8D343D91737196B636F90799`。没有重建或启动 AOT 产物。
- 只跑了变更 `park-ordinary-task-wait-forms` 的 OpenSpec 严格验证，真实退出 0、双 EOF、自然归零，收据 `A42AECA8F97DD3D106B3183988B8F6EA03D1BB8EA4B82A530D7FD875E6361129`。

## Wang 测试清单入口

- Windows 源码 VM 新入口 `wang run tools/test-plan/src/windows.wang -- …` 对当前清单和基线各限制 1 MiB，不扩大沙箱。两个实际输入皆为 1,048,576 字节，输出正好是独立预期的 271 字节报告，SHA-256 `7FA401663F64E57BA3E483CBA3EEBD423BDA75742A982B0C8CC796DFFB165850`。当前清单多 1 字节、基线多 1 字节、或身份字段含非法 UTF-8 都各自真实退出 2；分别报告 LimitExceeded、LimitExceeded、InvalidUtf8，stdout 均为空。
- 相同的两个 UTF-8 Wang 单项在一个严格定向组实际 2/2，无跳过。含四个工具调用和严格组在内的五个 Job 均两流 EOF、自然归零，无强制清理。收据索引 `666F409B359E8A1EA4AB6DD2A3B9EEA8E39882E2F104F91FF4119ED438A88F1F`。原通用入口不改输入上限；这个结果不涉及冷归档、原生或其他平台。两份满额输入的这次定向流程在相邻启动记录间约 58 秒，属单台机器的观测，不是吞吐承诺；下一步去掉常规输入不必要的逐字节解释开销，仍保留同样的拒绝条件。

未用 GitHub Actions，未跑全量 Windows、72 小时长稳、真实 MSI 或跨平台检查。只认领本页限定范围，完整基础契约仍为 7/25。
