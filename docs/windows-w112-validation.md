# W112 Windows 局部验收

Foshan / Windows x64 MSVC。基线 `034641d101fe4fe900f65b3583810bc29d0a6cdb`，初轮产品 `b7878bfed29c31fbb8231a136d571f0215214bb2` / `f7f153b6c570569c90c4aa0d4be40d26da17c314`。Win64 线程让步修复实测 `e33705223161196b6abc28a6c20b98b2d360c217` / `df46767451ba1456e56997ece71a99b2088035f0`，仅改 `thread_yield.rs`；Win64 运行时对象未变化。

- 纯 Wang CSV 有界 UTF-8 批量输出，Unicode 分隔符、引号、CRLF，以实际字节验证范围，失败不改动目标缓冲区；现有 reader 与模块授权不变。
- C ABI 的 Set 重复添加不改变结果，按下标写入时拒绝和其它元素相同的值；空归档不会用空指针构造 Rust slice，报错保留当前代和句柄。
- 编辑器区分模块名义类型和值，保留 enum qualifier 与导入别名优先级，不扩大重命名权限。
- **Win64 自链接线程让步。** 显式 `Thread.YieldNow()` 使用同一 Windows API，但不保证运行顺序、公平性或等待挂起。首次真实根 PE 在导入表数据地址触发访问违规。只更正这一调用，走进程内可执行的导入跳板，再从命名 IAT 槽跳往 Windows 函数。实际链接 PE 结构核对，以及主线程和普通 worker 的真实源码／独立原生对拍都通过。未启用其它后端和宿主路径。

## 实际本机证据

- 单次初轮锁定离线 Cargo 收据 `585C7ACF141FCF95EF9B75F9557ACDA811A3486CCD4AA2335C347ADBEEE7B89E`，初轮真实 CLI `A579ECF61935BA7E49870D81380E80B8C34E92229F1113328595CE7ACE3D11E5`，完整 CSV 源和复用的 Win64 FS 对象可在实物中核对。
- 初轮九项 Rust 定向中八项通过；实际线程让步 PE 根调用在 `before-yield` 后以 `0xC0000005` 退出，原失败 Job `D1F434044B8A868CE41748092D535D16BD437255FF3D583560B4F3FB348294E5`、初轮聚合 `3E0684B3F32FB9B056026AA5C3D0D03BD7DE7A3AE4B40D8E39B517CB169BD88A` 保留。修复后仅重编相关 AOT/CLI 目标 `0E554DCD05DC8EEFCD534EA5A0D7130930B8FCBBD55160F6216B6283CE8D7B2F`；实际链接结构和两组源码、构建、隔离 PE 都通过，聚合 `BF67DE48DA1234DED63286AD07D86B9C1406BD05E30980EC003C4E8D5C1FE6F5`。其他未受影响通过项不重跑，九项不同的 Rust 定向检查最终均通过。
- 三项纯 Wang CSV 定向源码用例通过 `3AD80195D2E5AA4D6225F758924E1DFE892C7C83DE06F3FF5CAC6DC1FD36D2E1`，覆盖多语言字节、现有 reader 分块回读、拒绝和写入窗口外哨兵保持。严格 OpenSpec 实跑通过 `EF6380267D43DFBA55544F53D729B95039C316ABB7CD6C35070239297A035AC1`；未把该验证当成旧 reader 全量回归或 CSV 原生对拍。
- 所有测试外层进程均受控、实测双 EOF、自然归零。编译需要独立回收经验证同 Job 的专用辅助进程时，不记为自然退出。空归档夹具不伪造超长可访问缓冲，未宣称实测该分支。

未使用 GitHub Actions，未运行整仓、72 小时长稳、MSI 或其它平台。本地总估算 78.97%，完整基础契约仍 7/25。
