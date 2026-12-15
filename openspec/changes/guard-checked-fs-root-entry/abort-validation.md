# 私有 ENTRY_V1：受理计时器与观察帧后，根错误不被清账吞掉

2026-12-15，Foshan Windows x64。唯一源码修订 `662a4464a2de06fa0ea385eacdf44022ae6dfafd`，
tree `32a2f994b2ff80694a1b8fea2e35a2f69e44ba04`。只验证 [FSL3](passive-abort.md) 约定中的
一个 FR_TF 图：受理计时任务与一个等待帧后，根执行源码 Panic。不是 [源码 Cancel](cancel-validation.md)、
观察者故障或计时器拒绝。既往镜像和收据没有替换，未重跑。

## 真实结果

应用在独立空工作目录、无参数执行一次。**根返回 1**，不是返回 0，也不是把超时回收视为成功。
stdout 恰为 3 B（`43` 加 LF）。stderr 恰为以下两行，每行一个 LF，合计 23 + 75 = 98 B。
只断言 stderr 内的顺序，不根据两个独立管道推断跨流时序。

```text
wang: root interrupted
FSL3:T=11,F=11,R=11,N=11,P=1,J=0,W=11,S=11,A=0,B=0,C=1,Q=1,X=1,Y=1,D=00000
```

- `Task.AfterMs(30000)` 的时长仅是请求。P=1 表示观察者确实已双索引挂起；Q=1 进一步要求
  本代根在图锁内因返回错误而撤权时，原 T 尚未请求、未终态、未转入服务 claim，原 F 同时仍在两条索引，
  各一张票、pending=2，无工作线程、无交接，尚未为专用错误批次记账。不是从耗时倒推。
- X=1 对应原计时任务实际取得 APPLIED 的撤权请求。Y=1 对应同一错误通知批次已排空、
  清除请求指针并归还 outstanding。C=1 是带服务代号的原任务终态 Cancelled，非 Failed。
  不要求 Y 与 C 的先后次序。A=B=0，无源码 Cancel。
- 按唯一源码和实际输出，观察者由 Join(false) 执行打印 43 的分支。J=0 只说未领到 Join(true)；
  观察者可以正常结束，根的原始诊断与非零结果仍保留。
- T、F、R、N 分别记录计时服务责任、观察帧、逻辑交接和观察者通知的进出各一次。
  W、S **分别**来自原工作线程、原服务线程的 WaitForSingleObject 信号和随后经复核的原句柄
  CloseHandle 成功。关闭句柄、逻辑归还或外层 Job 归零本身均不能替代线程信号。
- D 的五个实际余额指示为零，依次为 deadline_active、live_resume、outstanding_v2、
  notice 或 request、pending_workers。既有撤权清账路径在对应结清点取快照，既有入口完成
  FR_ABORT_DRAINED、closed、main 返回值和首错报告核验后才输出。不是 FR_SETTLED，也不是通过计数判定根退出。
  这些是私有对象内的被动观测，外层逐字节、逐字段验收，不是独立操作系统追踪。

## 构建和链接范围

唯一项目 `private_fs_root_ledger_abort_v3`。新 target 仅运行一次
`cargo test --locked --offline -j2 -p wang-aot --lib --no-run --message-format=json-render-diagnostics`，
debug=0；按实际 compiler-artifact 定位并核验、冻结原测试镜像及 .d。
一次 CL /c，按 [19 项实字节配方](passive-abort.md)，四个私有开关 ENTRY_V1、LEDGER_V1、
LEDGER_CANCEL_V2、LEDGER_ABORT_V3 均为 1。入口对象 AMD64，303,456 B，1,183 节，3,681 个符号表记录，
唯一标记 `wang_fs_root_input_v1_13d95bfe96c7393c48defeb696db712aab3a80978ee77b470cbcff32ab7a7bb8`。
原栈对象按相同私树 chkstk.asm 原始字节、ML64 身份、参数及回执复用，未重汇编。
Types 六项标记 `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`。
Sync、Log 仅认实物字节身份；私树 Log 和栈的源码换行与当时公开树不同，不宣称跨树字节一致。

同一 Rust 测试镜像仅运行 `linker::coff::checked_fs::tests::fs_root_pair_link_observed_abort`，
exact ignored 1/1，96 filtered。交换 Sync/Log、将同一入口对象冒充普通、FSL1 或 FSL2 输入均被拒绝；
同一项目普通 prepare 不认领。实际生成代码边、保留入口均有 `wang_fs_root_body_fault_v1`，
均无 `wang_fs_root_cancel_v1`（输入对象本身仍定义它）。按相同字节链接并核保留集合；不读写持久缓存。
独立核对新代码、链接输入和 PE 摘要，PE32+ AMD64 66,048 B，入口 RVA 0x3590 位于可执行 .text，
七节、23 项 kernel32.dll 导入。链接收据在运行 PE 之前封存。

## 四个独立 Job

均在挂起时登记至各自空 Job，复核唯一 PID 后恢复；两路 EOF、根进程返回码和最终 Active=0 均实测。
构建列为进程退出/收尾检查总用时；链接与应用为进程退出/实际观察到 Job 归零用时。

| 步骤 | PID | 限时 | rc | 毫秒 |
|---|---:|---:|---:|---:|
| Cargo | 59600 | 420 s | 0 | 109552 / 109585 |
| CL | 117172 | 60 s | 0 | 1020 / 3052 |
| 单项链接 | 16884 | 30 s | 0 | 1389 / 1391 |
| 根错误 PE | 78716 | 15 s | 1 | 69 / 82 |

仅 **CL 的 Job 不是自然归零**。编译器真实 rc=0、双 EOF 后宽限 2 s，剩唯一后起
VCTIP.EXE（PID 109288）。按工具路径、摘要、进程句柄、创建时间和两次 Job 成员关系确认，
仅终止本 Job 的余项（auxOK=true，forced=true）。未按程序名终止其它进程。
应用退出与 EOF 均为 69 ms，此时 Active 仍为 1，82 ms 自然归零；不推断中间快照的成员身份。

## 尚未覆盖及最小接入顺序

1. 此处只实证 FR_TF 的一个错误点。先补齐首错和撤权契约：尚未建立 T、仅有 T、已请求取消、
   合法迟到、无法交给 OS 的失败，以及 TLS、移交、信号、关闭故障。所有权不明必须继续保管；
   尚无通用恢复、跨代复用或任意任务清账证明。
2. 在未加观测的正式版本中确定同一入口 ABI 和唯一授权、归还调用边。先按整图证明决定是否认领，
   未命中整镜像保持兼容路径；认领后角色矛盾或对象错配必须拒绝，不能切回旧调度器。
   当前 `checked_fs` 仅 Windows x64 MSVC 库测试编译；FSL3 的终句 Panic 不是默认 RootPlan 权限。
3. 再把实际生成、受信的同源对象集、预链接闭包、缓存新域和回退版本作为同一交付单元。
   在旧缓存命中前复核证明，实测正式入口、参数/退出码、失败清账和未选镜像兼容性，方可讨论启用。
   本收据不证明未观测对象等价、生产 ABI、默认编译、CLI、Hosted、其它平台或完整测试通过。

## SHA-256 索引

私有收据组 `fs-root-abort-662a4464`。前两项为链接记录中的摘要，其余为实际文件字节。

| 项 | 值 |
|---|---|
| FS-GENERATED | `5B987DB3603F7903615E304BD7559F12AD3D70A3829127F380F263051A40A924` |
| FS-LINK-INPUT | `554FF75F81BC8B402E648B8916B24B74652779E09CDFC7837A4D320633F93047` |
| artifact.d | `CACF06BACD37C5E37FA68CFC986AEF5AC0978058544CEFEFBF1C05DDEDA03772` |
| artifact.exe | `BB88F8AFF9FC3D7333C66AEADF0CA58166DF17D914595ED19080561F93D95C8A` |
| artifact.json | `E0B8053CB7E1E851DA8CBFE874B2E3B1EF1E8181F9823558F02D37EE29884999` |
| cargo.admitted.json | `1086E18930663F367399F070B86C23AF804C68A8BDF944DDD277DB247B72D398` |
| cargo.err | `07E00045369E9C001AB5708158B3427DAB24417B6A1A3D52D99294746ED491DD` |
| cargo.json | `577FFB52B703DDF9EE10BB394117CE612A1FB32782B2BF7C8E89CB1188D3B329` |
| cargo.out | `ECC471A8630CD6787B9304AB56ADBA92AA7B4879E76FE06A5C3CC7E81A7A8155` |
| cargo.start.json | `4E6874C8A52D00016D0365DF38BC7A634314EB29A2531FF835D3B92EB610B462` |
| cl.admitted.json | `585AF627CE95DFF9DCDC2B67CCAF4072A93FBB4A01FBACA542058D3DFCF5A201` |
| cl.err | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| cl.json | `6DD66A24FCF25E884DDD1D969FA7F5EA8D958EC4EA42175CFCD603A8243A8069` |
| cl.out | `BF42D5BCD13BB41E220873448C1C8A4853F8F23BC2DC2D47D00C523665DBCBA4` |
| cl.start.json | `8C1E9FE5F3C184B93DA5EE976560C4A9827E53B1AADFAE522812A18A29CAACA0` |
| entry.json | `34D59774E75C3DD2F77EEE112089261140130B30D34C95F2C225718FF21A7021` |
| gate.ps1 | `5BA88F1D0A7F6834BF1355FA9E5B359D932B11077E4780ECA070BFBF68094C37` |
| inputs.json | `86D49827A89288E1207956EEC42F55229310C09C490A4A50A406721E75B6960E` |
| ledger.admitted.json | `BFE5957ED466D3447DDCE09790EDE470608907C494410CC47756F2F8DB7F3181` |
| ledger.err | `FAC5F202B791D12061DC7FF54800A3D2C2D097DEC5F6250FF7A80A56D5BDC944` |
| ledger.json | `275E688A005968F3B2FBC61AC2C67765EA94CF0C287FA6918A0D696133484BFE` |
| ledger.out | `0E55092AF0746630C98D1B2E0D960617C33F8EA7B55739FD18CB7CD5342A28CA` |
| ledger.start.json | `6380736D5AC16548AE155B0082510277C3A72980844DF4E28D2AE1AE68ED7BB6` |
| link-inputs.json | `48420CDE2C42C43F52C7BDD47D22D0DAE4E114475B8DA81FF18A7138EB52DBA9` |
| link-only.json | `484E5F6144FB152CDEC936A28B0D84A3DDA6136CD6903EA92E2F85D562CB8B8F` |
| link.admitted.json | `10E3516C0E432F7307E6E61F6BC09AD3A3AFEC0E406D9B6F7344CA9960B83CB1` |
| link.err | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| link.json | `6D521BF3C71DBC221A981BCACE44BB1F68F020093288420F9EE9E7E9C195EF11` |
| link.out | `246EB710B4DCB8FFBCCE06A296C9EE6C3D26C218FDA975D584EB4E1DA12EB05F` |
| link.start.json | `C8C57AE13BAE38416BA2D7300153153FCA821D68624D9CB0F0234DF0134FA1C9` |
| pair/checked.exe | `04D4180C706FE81F0F2EBCD0B442D1E14BC2DB59700E1C7A607BCABAB10C16BD` |
| pair/entry.obj | `08A6215038F0841AF849DE42469FB009DE23A80318599806DA0E644A783C388C` |
| pair/input/main.wang | `A5554085A53E2EE19E1C2FC615ABEC6433695A1BE2FCEED1225ECD0ADD59116A` |
| pair/input/wang.toml | `3A49EA25B53A818AF99018D81E279E60820EA8EC670902D131C7D81DD2B0FC26` |
| pair/log.obj | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| pair/stack.obj | `C318B20DC812EAC3CB080060CF86C09A3917ABFC39A86D4FC4594A293244D1AB` |
| pair/sync.obj | `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942` |
| pair/types.obj | `BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E` |
| result.json | `2FB7DED3BC4C44B52DA34A369559C49DB308692EC443491B052F1263A4F9441E` |
| stack.json | `E9D048599F72102AE728B140D532E53470DC48424173A564D25AAF2A6FBEC7C9` |
| started.json | `E0FC92BA367902CCCD59AF4C244392FD90664F41136A3765C3CAF65EC4F78525` |
