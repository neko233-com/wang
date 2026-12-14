# Win64 Case V2：W4/W5 私有合批回执

**结论仅限以下私有源码。** 在 Foshan Windows x64 的一次 Cargo 调用中，3 条结构检查和 1 条显式纳入的自链接测试均通过（0 ignored，82 filtered out）。新链接的单个 PE 只执行一次，8 行按预期出现：6 行 ok、2 行有意 FAILED。它在 230 ms 自然返回 **1**，不是 Stop、进程异常或超时。严禁把结果解读为公开 CLI、Hosted 或当前生产对象已具备 Case V2 语义。

## 身份和编译边界

- W41 底座 `9cac14cb742e270196a608074d23497544f50575`，W2/W3a 源码重放终点 `31e070eb52229210708a3ccb67ec249b7c87490e`。
- W4 `1ab8048ff87a5bcc69ab04ff16027fd2a9ed68d0` + `1dad904811ef55770597460b5e17aa61519ee5bf`；W5 `c6c6613a9cc6b061d7e25fcf5028562cbfc83e75` + **实测源码** `b4830fdc16f10b9081c1aea04e08e7771fd3cbfa`，Git tree `c636dbef8aff8a19eb4b040a0d00b42c8c3c57fd`。前后工作树干净。此处的哈希不为以后的移植背书。
- Wang 输入和检查在 [deadline_case_domains.rs](../crates/wang-aot/src/linker/deadline_case_domains.rs)，Git blob `46b0075770179d489b2c22a5e5efada80dfbb511`；观察器 [deadline_case_runtime.c](../crates/wang-aot/tests/fixtures/deadline_case_runtime.c)，blob `c783321af86f1e7d2ed1c4e3ce94a0677f089f1e`。C 只观察真实调度，在故障触发前等到受检条件成立；没有替换生成的续体、伪造响应、终态、时钟或票据。
- 仅 `#[cfg(test)]` 的 linked-case 构造器与探针对应。探针包含同树 runtime.c，私有宏为 `WANG_FREESTANDING`、`WANG_FS_OWNED_PACKET_V1`、`WANG_FS_CASE_V1`、`WANG_FS_CASE_LINKED_V2`、`WANG_TEST_CASE_EVENTS`、`WANG_TEST_FRAME_CASE_EVENTS` 和 `WANG_PRIVATE_TIMER_PROBE`。未设置 `WANG_P01_TYPED_ASYNC`、`WANG_VM_ROOT_QUIESCENCE`、`WANG_AOT_CC` 或 `WANG_CASE_V1_PROBE`。
- MSVC 14.44.35207：探针和同树 runtime_types.c 分别用 `/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /c`；后者另加 `/DWANG_FREESTANDING` 及 `/DWANG_TYPES_SOURCE_MARKER=wang_types_input_v1_9d1842f8114fd4c16200d8352ffd45f9bc49f35a6c18ab8055c2ed2cbaf74a93`。标记由当前输入表和文件原始字节计算，编译后再次比对。ml64 以 `/nologo /c` 汇编同树 chkstk.asm。仅将生成的 deadlines.obj、探针、types 和 stack 交给内部 PE 链接器；没有安装 marker 或替换 assets。Cargo 的缺少生产 types/log/sync 对象警告符合该隔离树配置；仅有的 W41 FS 对象不是新 PE 的链接输入，更不是当前公开 FS。
- 单次 Cargo 参数如下（独立 target，离线，test/dev debug=0，incremental=0）。4 项全部具名，包括最后一项原本 ignored 的测试。没有运行历史 W2/W3a 组。

```text
cargo test --locked --offline -j2 -p wang-aot --lib -- --include-ignored --exact --test-threads=1
  linker::deadline_case_domains::win64_linked_deadlines_require_the_exact_role_and_duration
  linker::deadline_case_domains::win64_linked_deadlines_use_one_service_not_an_unproved_helper
  linker::deadline_case_domains::win64_linked_deadlines_require_a_single_checked_frame_and_exact_capture
  linker::deadline_case_domains::self_link_deadline_cases
```

## 一次构建、两次暂停、一次执行

用私有 BeforeExecution Job 在进程恢复前确认归属，分开读取两路输出。表中“清理前→后”为该步骤自己的 Job Active。自然退出指根进程实际返回，**不**表示每个编译工具的附属成员都自行退出。

|阶段|PID|时限 ms|实际 ms|自然返回|清理前→后|
|---|---:|---:|---:|---:|---|
|A 探针 cl|89776|45000|593|0|1→0|
|A 外层|54900|680000|4334|1|0→0|
|B types cl|83808|60000|811|0|1→0|
|B stack ml64|30788|30000|45|0|0→0|
|B 单次 Cargo|33056|450000|89319|0|1→0|
|B 构建外层|101924|680000|95773|1|0→0|
|B deadlines.exe|73872|15000|230|1|0→0|
|B 执行外层|33224|50000|2134|0|0→0|

1. A 的 cl 退出 0，双流 EOF（C5286、C5287 两个枚举警告）。额外的 1.5 s 观察期后 Job 仍有一个成员，初版脚本报告失败并清理该 Job，未推断其身份。A 中未启动 Types、stack、Cargo 或 PE。
2. B 核准原文件、回执、blob 列表和探针 SHA 后原样复制探针，不重编。构建工具的正常根退出及双流 EOF 后允许仅清理本 Job。Cargo 4/4 和自链接已完成，但收集哈希时脚本误找 `debug/deps`，在 PE 启动前暂停。真实路径来自 Cargo stderr：`debug/build/wang-aot/5582cceaffcbe411/out/wang_aot-5582cceaffcbe411.exe`。核对同名 .d 中真实源码、生成资产表及目标、原始测试回执和全部链接输入后才继续。未重编、未重链、未重跑测试。
3. B 执行外层仅启动上述已核验的 deadlines.exe。内外层都自然退出，两个 Job 在清理前已经为 0；没有触发时限或靠终止进程获得结果。下方哈希对应已保存文件，不是重新执行所得。

## 观察到的结果

stdout 的每个测试行前均有 `\x1ewang-test/1\n`，下列清单仅为可读性省略此前缀。原输出含所有前缀和末尾 LF，和预期逐字相等：

```text
test a_finite ... ok
test b_range ... ok
test c_cancel ... FAILED
after deadlines
test d_clean ... ok
deadline-case-clean
timer ready
test e_ready ... ok
timer declined
test f_declined ... ok
test g_parked ... FAILED
after frames
test h_clean ... ok
deadline-frame-clean
```

stderr 恰为 `deadline primary\nframe primary\n`，无额外前缀或尾行；没有越过两个 Panic 继续执行。两条流分别比较，不主张跨管道到达顺序。

- a/b：根与普通 worker 的短定时器完成；动态 60001 ms 得到实际 Failed 句柄和原因，拒绝不占物理 pending。子任务失败不等于同步根发出 Panic。
- c/d：在根 60000 ms 和普通 worker 的 60000 ms 均已登记、父本体已退且线程已清、父仍欠后代时才触发首错。失败后同域清空，父共享 token 不被写入。独立 30000 ms 外域计时器始终在队首，失败返回时是唯一 pending，未被本域取消或等待。它由创建者取消，下一例按正常路径清理。
- e/f/g/h：只覆盖经证明的根 `Task.LaunchResumable` 和 `ContinuationPlan::local_deadline`，PC0 本地登记一个独立定时器 → PC1 Join → Stop。真实完成和拒绝走不同观察分支。g 在确认 60000 ms 目标和等待帧分属独立票、帧在真实 dormant/target 双链且未占线程后触发首错，不靠 sleep 推断入场。第二个独立的 30000 ms 外域计时器同样留存至失败返回，并仅由其创建者释放。h 正常完成。
- 探针在 e/f/g 分别观察一次真实 release-only 回调后的事件；每例检查终态、返回 R 与通知 N、无残余等待者和域归属。两次失败均在域截止前退票，未进入 Stop。此组不证明任意多站续体、跨域通知的所有交错、超期 Stop、通用 Arc/FFI、Hosted、VM 或生产 CLI 的完整协议。

## 保存文件的 SHA-256

A = `d022c17e61c64afe9345ce2024c127ea`；B = `0cb74224d2de473abc16fbb62cff06cc`。仅记录摘要，不把对象、可执行文件、个人路径或本地辅助脚本纳入版本库。

```text
0E59887FBBCDD725C05B2EE465D72230A21EAC29539D11969CDE86ACEFC32011  crates/wang-aot/src/runtime.c
7DEA62F8844639CF1506F7FD45FEE25CB300660127A68CF6607D8DAF65ED2131  crates/wang-aot/src/runtime_types.c
C58A91F3FE8C0FC901DB86482A827E9F3EBE6F3602FF179C6CCE11F7BD05BA60  crates/wang-aot/src/chkstk.asm
12433C12FA115F8DC6D18F6A1EF352DE49308B639910358B7D786022EFB6416C  crates/wang-aot/tests/fixtures/deadline_case_runtime.c
F3D59F2D4D0A6275D6109FEE8AB6451D24BE0F197E09AE9FD5F7A8EEF9A27DF6  crates/wang-aot/assets/runtime-fs-x64-windows.obj
23BCFD62E4D74A3E69FA39FFFFAA0CCB029365A85D903F067E78B251591614F7  wang_aot-5582cceaffcbe411.d
3D64B4F1DD3319AA8F3197954BA6B713987AB45CA7BDF7D587A8732E1570A216  wang_aot-5582cceaffcbe411.exe
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  A/adapter.err
707DEEDB782C21F87BE437F738CDF8391D0C485703A5F8F6E259D4FE56773B68  A/adapter.log
8ACD1EA302A8C55349A9A8256C0F53E05824F9CD6C8EC6FCBC89EF8357DE4083  A/adapter.out
84A8E9ACC4D7E07718611C4AE93F02A710EF9DA87A29C13F4A9AAE7B0351ADB2  A/blobs.txt
C769489F860A5DCA186AB46756B85509497852581E47A495205129F7216A4034  A/deadline-probe.obj
9EACF6A690D1DC9593D002F2DCD7FE682F1BDF794A6D667D4947E21171A2F1EF  A/enter.ps1
AD92DA28A8A4FAD2ED09CE6A92122B66C969BCA1B5907DF69C306625EAC60E2C  A/inputs.txt
E72FECEB7C7C1260B646A9025B1B426E710A775915E89F8E9A34662F3642890A  A/outer.err
EA8C0D118B16090D38D0A411C5DF1774A552CB95D9E7D8367219E6E3A7643C1A  A/outer.log
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  A/outer.out
0B5D1CD08BD020ED87D781B34C7DD63D26F17C7A2D8739822F415154ACE7656E  B/artifacts.txt
84A8E9ACC4D7E07718611C4AE93F02A710EF9DA87A29C13F4A9AAE7B0351ADB2  B/blobs.txt
35827E9E06215A750D256CD72E2AD0E0DDA68C4D5A9D46207427F5B0695335DC  B/complete.txt
563802DE3065BF178CA38E5F8988020EACF8B2E7EF74A470876653A26E2E0E68  B/continue.ps1
C769489F860A5DCA186AB46756B85509497852581E47A495205129F7216A4034  B/deadline-probe.obj
198F608605A8DFD30C1410C0C7C785FD5419D200805CCF2EB791BCAA075AFA92  B/deadlines.exe
926C8DD1B9CDCB4CE665D2765E5B921FDF5522B25E161CEC0D9FF2AE37E2FDDB  B/deadlines.obj
371E9448B8FCCBA0A3A67FA8E8C392C75A31B085D4A3A65DE237F206E04BFBBC  B/expected.err
CE6DF5A16A3D4966B8D55D4708AC843B09BDA639DFF24BC94E0A118EE2AC9F41  B/expected.out
AABF845FB99F93EFA4931E0E1DF31D73A9EA8764A33D7EE0301C974E4098BF11  B/image-artifacts.txt
371E9448B8FCCBA0A3A67FA8E8C392C75A31B085D4A3A65DE237F206E04BFBBC  B/image.err
FF950419EBD380879D3D7CAC108AA6BBE5BC015A282CF26D1014D546D8AB6322  B/image.log
CE6DF5A16A3D4966B8D55D4708AC843B09BDA639DFF24BC94E0A118EE2AC9F41  B/image.out
05E59F37BB84B8C27EDED55CFCBF53232BD88D8C089D7C94BA5BFCDC5AE978AD  B/inputs.txt
48ED9DD23561DC7B732A8852907EB828A52119498536AF6BF8FBDABECEC3EDC1  B/observe.ps1
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  B/outer-image.err
233B8DF1AB892259CFA7756D866C0F6E9286B8948597D49B723446C57958F9D3  B/outer-image.log
35827E9E06215A750D256CD72E2AD0E0DDA68C4D5A9D46207427F5B0695335DC  B/outer-image.out
5ACA9EE5727627FE394AD79A74A5143049B66957CACED6D76487AEADD4CCAA94  B/outer.err
731CD54E55DC8586AE12BD44B8C530C930FF4F658A8DB7EC5A6CC44FADE6F384  B/outer.log
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  B/outer.out
29E206762EC722F17890B0A79310CD9226923931BFD2EAFB4758C54C3A26E16E  B/proof.err
2FAE5E2C809C0EEA428140AC9F9A5219FDAA6DEC1196E53FA6D98487998C3790  B/proof.log
50CE139E319FB47D99918F7C073598ECAE3E4F008E2DF01B07E8AE1CEE962B9E  B/proof.out
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  B/stack.err
4CC2C075265D47D2B1293398B418C912E15F6D805CF35D204FD30BB835EE81B1  B/stack.log
25C5C6D7C83545CD8337573666886B40D19DAF77D1E4C6A2488B99A01B74134C  B/stack.obj
41862DB820F443C3720460C73ACFA1BCE9A84FB25F74F8E4B191D6DD0B34BE94  B/stack.out
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  B/types.err
9FAA9846D3FD834B32C858F0764C35050B1E7A737D51F05087A1CFA5A48FCCC4  B/types.log
DF3B1D04B0B0E967DEF1D841D072A203712868092363BFF53AD217E357534E94  B/types.obj
EFE05EC09115AB956D22E27EDA690F14DCE4DCA38247C7367B7328E8D408A254  B/types.out
```
