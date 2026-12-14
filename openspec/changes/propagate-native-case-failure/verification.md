# 焦点验证：Windows x64 / MSVC

基线 `5a1b905`。原生用例原本会在子调用失败后继续打印哨兵，后续 Panic 覆盖首因。修复后，VM 和实际 Windows 原生测试程序在同一个 10 例文件中均为 2 通过、8 个预期失败；没有失败后的哨兵，最后一例成功执行。另一文件在初始化时故意失败，两例各收到一次原始诊断，均未进入正文。

## 产物

- 在 Foshan 通过 `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force` 从运行库源码重建 Windows x64 COFF（MSVC 19.44.35228.0，脚本合并 chkstk），只提交原有受版本控制的 runtime-fs 对象。
- 本机同一构建流程：修改前 SHA-256 `530a8d33552cdfe38a427385b4cd89724f24cbf5a9e55dd2d872bc0787a8ec65`；修改后 `dac4518ceda2db260d7f6823f62b8c4082ede7fdaa16f5122927958b4c85ec56`。这是本机重建对比，不宣称不同机器编译产物逐字节相同。

## 已执行

- `cargo test --offline --locked -j 2 -p wang-cli --test native_first_failure --test float32x4_memory --test checked_assertion_exits --test scoped_index_traps --test packed_local_records --test numeric_task_traps -- --test-threads=2`：20/20 通过。故意失败的临时 Wang 文件由测试程序检查退出码、诊断和后续副作用，不计作仓库失败用例。
- `cargo test --locked --offline -j 2 -p wang-aot --lib native_case_tests -- --test-threads=1`：3/3 通过（未初始化资源不释放、拒绝的 SIMD 写不可达、普通程序不引入测试轮询）。
- 对 `tests/checked-assertion-exits.test.wang`、`tests/f2-global-init-order.test.wang`、`tests/checked-float32x4-byte-access.test.wang` 分别执行 `wang test <file> --strict --native -j 1`：2+2+1 通过，0 unsupported。每次外层限时 45 秒并在 finally 中核对进程退出，按独占工作树和临时目录核查无本次遗留进程。

只验证 Windows 局部组。未跑全量、跨平台或 GitHub Actions；不把同步失败处理等同于后台任务隔离、捕获机器异常或用户可配置的逐例超时。
