# CaseV2 E：所有权状态的值模型（私有收据）

**2026-12-15，Foshan Windows x64。首次单组 3 通过、0 失败、0 忽略、213 被过滤；0.03 秒。** 这是 Rust 单元测试中的决策轨迹，不是执行 Wang 测试入口、原生并发验证或生产能力。

实测源码 `3ee9e1ae382103c0225ac1cf3e88dd9a4fd0a8a2`，树 `b3ef1758ed85278943448fa8992ca4ac2e4c4273`。直接父 `78f2c6836a401cf6d8f1daf03e9ef345df406a4c` 只含[上一组来源计划收据](case-v2-serial-plan-receipt.md)。本组只在 `cfg(test)` 中声明并增加 `plan/tests/sidecar.rs`，实测前后工作区均干净。WK1 `1401631d59e0f1cd633e70bcb16a0682a106a23c` 的接口只作设计参考，**没有编入本组**。

## 本次唯一命令

```text
cargo test --locked --offline -j2 -p wang-core --lib -- --ignored --test-threads=1 checker::serial_case::plan::tests::sidecar::serial_case_sidecar_
```

唯一 Wang 环境项 `WANG_P01_TYPED_ASYNC=1`；dev/test debug=0、增量关闭。核实已封存的 A/B 日志和单元测试镜像、旧收据与专用缓存无占用，观察到其它重编译根 0，才复用 `v2w47-b59e9cd/target-typed`。A/B 的计划构造是输入来源；未重跑其旧测试或其它测试组。

- `serial_case_sidecar_close_before_bind_or_terminal`：转交前失去预留只回滚一次，不产生第二条成员债；另一轨迹中父可先退物理责任，待子发布后再发布父终态。
- `serial_case_sidecar_close_preserves_only_the_outstanding_use`：关闭时已有借用仍须归还一次，不能继续申请；比较两轮同源事件，拒绝上一轮的通知和归还。
- `serial_case_sidecar_independent_pins_and_dispositions`：分别输入两次均入场、第二次已绑定但未取得物理帧的轨迹。第一子 R 先于 N，第二子 N 先于 R；第二子的确认不偿还第一子。逻辑消费不退观察引用，换代或结束时才退。成员责任、调度引用和观察引用三者独立。

## 证据边界

模型从已检查文件投影选中身份、两站和词法发送位置，但以**输入事件**表示调用代号、发布、执行归还 R 和通知确认 N。每个成员用一个值标签，不等于真实发布批次或其链表。只模拟这份样本中每段至多一次发送的选择，不计算运行时分支。没有新建、借用或回收真实通道、帧、任务句柄；不验证内存释放、锁、并发时序、预约或容量实况。未证明生成的 Local 入口、运行时许可或真实清退；未构建 Wang 应用、CLI、AOT 或 C 运行时，未执行 VM、PE 应用、冷包或默认关闭版。

## 首轮日志与输入

Cargo 预先登记到专属 Windows Job，开始时间 `2026-12-15T00:38:44.1140016Z`，硬限 600 秒。PID 45520，exit=0，exit_ms=33332，total_ms=35172；timed_out=false、stream_timeout=false。宽限结束时 active_before_cleanup=1，**仅在自己的 Job 内清理余项**，stopped=true、reaped=true、active=0；不是自然归零。独占 scratch 无测试夹具残留。这是构建作业的回收记录，不是语言中 R/N 或真实租约的证明。

以下 SHA-256 对应工作树、工具和 `v2sidecar-3ee9e1a` 目录中的独立收据；冻结 Wang 模板按原始 1130 字节 LF 校验。exe 和 .d 仅为 Rust 单元测试镜像及依赖记录。

```text
7D6FB263115C781DD54FB5AE62CFB3529C7212EC969933BA5F5F111716A65F48  crates/wang-core/src/checker.rs
D4A9F8A0464760EF5E23BE66751634C7708521B493CC5C5EAB6743F7D818D2C2  crates/wang-core/src/checker/typed_async.rs
E7E04A1FBE4839587E8AD1AC62130ED634BBD7A35748BFDACFC2320516C2F8E0  crates/wang-core/src/checker/serial_case.rs
1D5E92EDA1F879471C2D6DAD90993494543F7F818BE0A1AB1BA7F044A45267B9  crates/wang-core/src/checker/serial_case/plan.rs
26E4DD02FBB43E1729C32861E849FF67C20F7555B2ADE9BBAE0E8650B14A9CF4  crates/wang-core/src/checker/serial_case/plan/tests.rs
70147E3AD3E1033C697CE9B7376DF274A01DB41DE51CAD0AAF3A578BD38DF066  crates/wang-core/src/checker/serial_case/plan/tests/sidecar.rs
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

390C59101F235396E6656A9C4E14DEB585A4B80195C70E664EAB960DFBE6F0E5  inputs.json
003ED65A55A06A52F92DF1F32BF510B5874E840D0DF5670C2B5348D211936DCF  cargo.start.json
61351F53679AD9A5D1F04D115861301551BC01BF057105C9480C6CD4393DE1F2  cargo.exit.json
6BDA0C11B50E67D1A77A54D859EB2872F84656F9EA2083A533C1ADC90C01FF70  cargo.json
4D4B9D50CA77909CC7785B4E0BEC29D97447DC3CA1E412996D20B6F20AAB805C  cargo.out
FCED88D83C2F7BF39297B37C46AB897BEE5C2B6083000B93BFF4609333214A91  cargo.err
DE6B72405FA3C13A00F47E72ACE2A65423334E6313BE31FC481E485FFB8CE606  wang_core-c53bca1528693136.exe
62C28F616D8C73FD7CCE30CDE022E3293AC3D57E6A6C149EDC2BD53A5D282A7E  wang_core-c53bca1528693136.d
711BFB9BE672E034B268805AE458A6BC477C7C3C2332F9F8210CAF84DD1AD7E5  unit.sha256
```
