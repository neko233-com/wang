# Foshan Windows x64：进度条计数与精确缩放

基于 `307569075809e994a3f9e2ddadb65a4fdf43838e` 的隔离工作树。只跑内置 cli 手写用例及进度条矩阵，不报告整仓、终端实机交互或跨平台签收。

## 先复现

先只加测试。旧 CLI（SHA-256 `DCAB2B6FD428EFC280822291A550ED6C7275369CCB3404E9386F6CEA49A1BD37`）逐字节包含本基线原始 cli.wang（`8762BFD51DC2C9F1891CC58ED446AC15667E7C7D7F3DDDB0F9C0851F397D8DB4`）。用它运行下方第一条 VM 测试，退出码 1：原 3 项通过，新增 6 项全部失败。总量 10、空进度撤回 1 显示 −10%；最大 int64 总量、刚到一半之前显示 0% 而非 49%；总量 9×10¹⁸、完成三分之一、宽 257 时未填充预期的 85 格。

## 再验证

1. 对照 FS、types、sync、log 对象摘要，保留旧 CLI，复用本机隔离依赖缓存。关闭增量和 dev 调试信息，运行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`。独立 CLI SHA-256 `B95E13EEE27F34965C953B9CEB7FC38E176975F4CB0BA55FD44E5DE61D7B93F9`，核对其中包含修改后的 cli.wang 及四个对象的完整字节。
2. `wang format` 对包源和手写测试执行 `--check`，均通过；`wang check crates/wang-core/stdlib/tests/cli.test.wang --json` 为 ok、2 个模块、无诊断。
3. `wang test crates/wang-core/stdlib/tests/cli.test.wang --strict -j 2` 与同命令加 `--native` 各 9/9，含上述 6 项及正常表格、颜色和进度示例。
4. `wang test crates/wang-core/stdlib/tests/cli/progress.test.wang --strict -j 2` 与同命令加 `--native` 各 256/256，覆盖原小计数矩阵。修复后两组均无跳过、失败或不支持。
5. Cargo 期限 420 秒，每次 CLI 入口 40 秒；逐个持有进程句柄、等待并核对日志，复查相应 PID 无残留。`openspec validate saturate-cli-progress --strict` 通过。
