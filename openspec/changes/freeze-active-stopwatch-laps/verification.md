# Foshan Windows x64：秒表有效分段

基线 `3fec236517630b87cdb56fbb6095c6b323edfa6a`。本轮仅覆盖内置秒表，不改变 Time.NowMs 时钟、惯用链式调用或宿主实现。不含其他平台、整库或历史自举原型。

## 原始行为与对照

原实现中 lap_ms 总是读取 Time.NowMs 并减去上次时钟值。新建和 reset 后基准为 0，实际时钟下得出自时间原点起的毫秒；暂停期间仍会把等待时间计入分段。原有累计耗时则只计运行时间。

先在旧 CLI 中逐字节验证基线 stopwatch.wang（SHA-256 `A7B1E71DE5B6A7CC9F467044F3FF2053A49F8A91179C50599868E291045030D3`），只增加测试，再用下面的手写组运行。原 4 项在两端均通过。新增 5 项中，Windows PE 有 5 项失败，VM 有 3 项失败。VM 的测试宿主可固定为零，掩盖新建和清零时的错误；冻结尾段、恢复、跨暂停的分段和仍会失败。无 Sleep 或基于调度速度的时间窗口断言。

## 修复后

1. 保留原 CLI，用本机隔离缓存和经核对的四个运行时对象，关闭增量与 dev 调试信息后执行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`。单独复制候选，核对其中确实包含新包源码和四个对象。候选 CLI SHA-256：`7D1262E96E37DC807F667F2C19135879FAB6F04742457700CB6AB054886367CB`。
2. 包源、手写测试的 `wang format ... --check` 均通过；`wang check crates/wang-core/stdlib/tests/stopwatch.test.wang --json` 返回 ok、2 个模块、无诊断。
3. `wang test crates/wang-core/stdlib/tests/stopwatch.test.wang --strict -j 2` 与同命令加 `--native` 各 9/9，包含重置、链式启动和停止、冻结后一次性取尾段、暂停恢复及总耗时守恒。
4. `wang test crates/wang-core/stdlib/tests/stopwatch/transitions.test.wang --strict -j 2` 与同命令加 `--native` 各 256/256，覆盖原有状态转换矩阵。两组均无跳过、失败或不支持。
5. 以自有进程句柄等待并核对日志和退出，Cargo 期限 420 秒，各 CLI 入口 40 秒。复核对应 PID 无残留。变更 `freeze-active-stopwatch-laps` 与规范 `stdlib-stopwatch` 的 OpenSpec 严格校验通过。
