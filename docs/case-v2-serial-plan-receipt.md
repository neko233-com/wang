# CaseV2 A/B：私有检查计划的单组验证（Foshan，Windows x64）

2026-12-15 首次定向运行，**2 通过，0 失败，0 忽略，211 被过滤**。只验证 `wang-core` 测试内的来源与静态计划；不生成、启动或安装 Wang 程序。上一轮独立的[同步来源图与内存证人](sync-source-graph.md)未重跑，不能并作本次通过数。

- 直接父提交 `e57e4d4be2bb82846751f8ecfd811495b6a0f543`；实测源码 `ad58926ac11c48e9802131a6a179dbd599312c4c`，树 `b82a345286b0bbb4be6d53c22d88e28fd66d7297`。实测前后 detached 且工作区干净。下列收据是后置记录，不改变被测源码。
- 唯一 Wang 开关 `WANG_P01_TYPED_ASYNC=1`，仅私有 `cfg(test)` 检查计划；dev/test debug=0，增量关闭。确认其它重编译根 0、前次证据独立保留、专用缓存空闲后，复用 `v2w47-b59e9cd/target-typed`。
- 命令：`cargo test --locked --offline -j2 -p wang-core --lib -- --ignored --test-threads=1 checker::serial_case::plan::tests::serial_case_plan_`。测试耗时 0.06 秒。没有运行旧证人组、应用、VM、CLI、AOT、冷包、原生测试入口或默认关闭版。
- 专属 Windows Job 在 Cargo 开始执行前完成登记，硬截止 600 秒。PID 16896，退出码 0，退出用时 37370 ms，总计 39259 ms；进程和流均未超时。宽限后仍有 **1** 个本 Job 内进程，仅清理该 Job 余项，最终 active=0、reaped=true。不是自然归零，也不是 Wang 运行时清理的证据。独占 scratch 无遗留测试夹具。

## 两个检查器断言

1. `serial_case_plan_binds_file_selection_layout_and_borrow`：读本地独占的 `.test.wang` 和配置。选择表不是信任来源；同一次完整检查恢复两项排序身份，唯一非空根 `m0::observe` 位于序号 1。核对直接启动、两个 int32 子站和三条函数引用，恢复区间为 4..9、10..13；跨站保留/退场/新生掩码为 1/6/6，槽 1 从 bool 换为 int32。通道形参 `out` 的三个 `TrySend` 词法位置在 PC 1、2、2，包含互斥分支，不代表实际发送三次。只改 seed 4→5，引用编号不变，但实参和来源摘要变化。
2. `serial_case_plan_rejects_selection_drift_and_respects_module_policy`：拒绝部分选择和反序；相同合法样本经普通检查仍报告 `E_ASYNC_UNPROVEN`。只允许 Channel 的模块策略也拒绝该计划，未执行被拒源码。

来源由本次加载的源码、位置、已消费配置、配置档与有效策略、锁摘要、私有目标域和完整声明顺序共同计算，不从调用方摘要重建。复核真实解析、类型和同次检查的已降级体与重新降级体，输出为不可执行的局部数据，不向调用方交付项目、函数体或可调用地址。这里的通道借用只是**需履行的词法义务**，不是活租约。未证明最终对象中的 Local 身份、入口唯一性、运行时归属与清退、跨检查缓存资格或公开启用条件。

## 摘要

下列 SHA-256 对应本次工作树与独立收据目录 `v2plan-ad58926` 中的实际字节。原夹具是 1130 字节 LF 文件；Cargo.lock 为本次工作树字节。下列 exe 和 .d 只属于 Rust 单测镜像，不是 Wang CLI 或应用。

```text
7D6FB263115C781DD54FB5AE62CFB3529C7212EC969933BA5F5F111716A65F48  crates/wang-core/src/checker.rs
D4A9F8A0464760EF5E23BE66751634C7708521B493CC5C5EAB6743F7D818D2C2  crates/wang-core/src/checker/typed_async.rs
E7E04A1FBE4839587E8AD1AC62130ED634BBD7A35748BFDACFC2320516C2F8E0  crates/wang-core/src/checker/serial_case.rs
1D5E92EDA1F879471C2D6DAD90993494543F7F818BE0A1AB1BA7F044A45267B9  crates/wang-core/src/checker/serial_case/plan.rs
5F6E20B60903CF7ADCF507F345F61367C3F8E225620BDC50C9E5017457A4CCDA  crates/wang-core/src/checker/serial_case/plan/tests.rs
F435BA28357E85791A816FCC0BD73FB88616DDC005DDD0F1A00F8528B4FA9D4D  crates/wang-core/tests/support/typed_async_serial.wang.txt
FF546773C8994526FD4FCD5FBD9D9AF556540872F0F8DA63677E7023D27B304C  crates/wang-core/tests/support/typed_async_serial_cases.rs
C635BB6C63A5FDDFF384F9F5E273A34022A00A659831F8E61FF7287FB2B9DCE6  Cargo.lock
933C86A568D6844504D16D3046D6FA7ECEA543943CFD6C1756EECAA429994DA1  Cargo.toml
64CA918174093096B833F91A0D3A7C4B54FBB2E63389C6BF3AF949CFAEB03E46  crates/wang-core/Cargo.toml
41A660FBB42384B920959D66EE00C4AEB79A5CEAB94C89F8B6517DD3B3ACF74D  crates/wang-core/src/ir/typed_child/pipeline.rs
C3961D308E1449CB658A6C8B487BB3063B9EC2823FFD8D6C889608FDBF49EAFB  crates/wang-core/src/ir/typed_child.rs
2F6AD610878D6BFCB3440EC9164F4260A009527446DDE776917DD5D15CE01786  cargo.exe
F541BDCFB8AA8D620AAEFD9D61EF2766261E8AAC163F63E210935093D72F92D2  rustc.exe
6B5A58D9F52C4BA30E2400EB98C4BDC7C3E13F24F5C5200425CEFA6A481CC0BE  job.ps1
5138800F164BC7A290D2F66C301AA038763EA93A1B4E9E8764EB707E7F5DE5FD  verify-windows-resumable-tasks.ps1

521FE27F94DCB7458DB70D7B4D61AE4F8F075F17EA891B000B8EA34B590E949E  inputs.json
C0332D924D89F3F53CB6DF6A45EBBD8E2C58F443147263DE9CFA6F3EFA77A8E0  cargo.start.json
3F28DD4178803B9D71C966C66ABBD2D146FF0212EA1FCCB0373797257A2451A3  cargo.exit.json
2DAECDA1380A51E7B13664C8BBB62880CB21ACA533EBB4D99782520EFD30135B  cargo.json
7AA5E3157F1282504090E709DFEA666DF9A6849F940C6BD823476F109A75126E  cargo.out
D56C11C392A4D3CF501B8EACC5220C140A75767BDEDD281C67C162191832C9CE  cargo.err
2FFAA310CA30645A9FD0AD5038197872675F15D86CF9A7D227EFE9457D2E082B  wang_core-c53bca1528693136.exe
AC3EDF42246C04C2E977E691D84B901C474225A37A7425C40FDD73A9F7F6A27C  wang_core-c53bca1528693136.d
CCE0F5BBF5BDC3EFE92897D1FD29968F32F6E8F0317D41D46C37F90BFD7550A3  unit.sha256
```
