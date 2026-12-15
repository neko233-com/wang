# 私有 ENTRY_V1：FSL2 真实请求、取消终态及账目

2026-12-15，Foshan Windows x64。只验证 [FSL2 约定](passive-cancel.md) 的一条源级取消路径，
源码 `c64b2d08586c407693864e5b17b12d5d8c0c189a`，tree `0f7ddf0008df463ba48791b379937f9237708887`。
保留 [FSL1 自然到期](ledger-validation.md)，未重跑它、[0 ms](entry-validation.md) 或 [60,001 ms 拒绝](deadline-boundary.md)。

## 实际结果

独立空目录，无参数，运行下列新 PE **一次**。进程自然返回 0，stdout 3 B 为 `43` 加 LF，
stderr 为下列唯一 63 B ASCII 行（含行尾 LF）。没有重试、延长计时或者残留文件。

```text
FSL2:T=11,F=11,R=11,N=11,P=1,J=0,W=11,S=11,A=1,B=1,C=1,D=00000
```

- 真正的 Task.AfterMs(30000) 由服务接纳，等待者在目标未完成时进入双索引挂起（P=1）。
  本轮确实看到了挂起。原约定不强制 P=1，更没有根据时长或终态倒推挂起。
- 原目标的源码 Cancel 在同代实际取得 APPLIED 并进入 FR_NOTIFY（A=1），
  本次请求的通知批次确实清空并进入 FR_NOTIFIED（B=1）；B 不代表随后已扣账或关闭句柄。
  服务对该计时任务的终态确认是 requested、done、terminal_cancelled 且无失败或失败原因（C=1）。
  计数并不证明 B 和 C 的先后顺序。这里的 C 来自带有效服务身份的结算点，不靠回读已释放节点。
- 业务输出 43 来自等待者取得 Join(false)；J=0 只表明没有领取 Join(true)。
  源码绑定的 Cancel 返回值没有直接打印。只凭 43、J=0、成功退出或短耗时，均不能证明取消已生效。
- T（计时工作）、F（帧）、R（逻辑交接到 SPENT）、N（通知责任）分别一进一出。
  W 与 S **分开**记录原工作线程和原服务线程上的 WaitForSingleObject 返回 WAIT_OBJECT_0、
  复核后原句柄 CloseHandle 成功，各一次。不是只依赖逻辑归还、Close、Job 归零或打印 43。
- D 是已通过正常结清后的五个余额指示，依次为 deadline_active、live_resume、
  outstanding_v2、notice 或 request、pending_workers，均为零。
  FSL2 来自当前私有观测对象，不是独立系统追踪器；只在既有正常结清与 main 返回核验后写出。
- **不证明**任意任务、跨代复用、重复或迟到取消、失败清理、根错误撤权、故障保管或未加观测对象
  有相同事件；没有改默认主入口、缓存、CLI、生产资产或 Hosted，也不证明共有 ABI 已可发布。

## 一次构建与链接

`private_fs_root_ledger_cancel_v2` 是唯一项目。新 target 下只执行一次
`cargo test --locked --offline -j2 -p wang-aot --lib --no-run --message-format=json-render-diagnostics`，
debug=0，验证实际 compiler-artifact 的源、依赖和镜像，再使用这一镜像。
一次 CL /c，采用 [FSL2 的 19 项配方](passive-cancel.md)（三个私有开关均为 1），
入口对象 AMD64，303,078 B，1,187 节，3,693 个符号表记录，唯一标记
`wang_fs_root_input_v1_7cbfc79d41f7198c10deadbfd05fbb2b55c15446c1e0e10b5bd6eb0aa5c6b9fe`。
仅复用同一原始 chkstk.asm、ML64 身份和参数已核对的原 stack.obj；**未重汇编**。
Types 六项标记 `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`。
Sync 和 Log 按原对象字节匹配，不替它们虚构标记。私树 Log 与栈的源换行不同于当时的公开树，
不以跨树字节相同为前提。

仅运行 `linker::coff::checked_fs::tests::fs_root_pair_link_observed_cancel`，exact ignored 1/1，
过滤 95。该测试先拒绝交换 Sync/Log、拒绝把实际观测对象冒作普通 ENTRY 或 FSL1。
真实同字节闭包中保留入口和生成代码边均包含 `wang_fs_root_cancel_v1`，
不查持久缓存。独立核对新生成码、链接输入及 PE 摘要，PE32+ AMD64 67,584 B，
入口 RVA 0x36B0 位于可执行 .text，七节，23 项 kernel32.dll 导入与前述 0 ms 镜像集合相同。
链接回执先于实际应用运行封存。

## 四个独立 Windows Job

启动时均为挂起进程，在恢复执行前确认各自空 Job 中只有已登记的对应 PID；
均实际等待根退出和双流 EOF，最终 Active=0。最后一列为退出 / 完成回收观测（ms）。

| 角色 | PID | 上限 | 根 rc | 毫秒 |
|---|---:|---:|---:|---:|
| 离线 Cargo | 58572 | 420 s | 0 | 89787 / 89800 |
| CL | 42592 | 60 s | 0 | 894 / 2923 |
| 仅链接 | 103192 | 30 s | 0 | 903 / 905 |
| 观测 PE | 49548 | 15 s | 0 | 63 / 78 |

仅 **CL 的 Job 不是自然归零**。编译器真实 rc=0 且两路 EOF 后，宽限 2 s 仍有唯一后起进程
VCTIP.EXE（PID 37620），核对原工具路径、摘要、启动时间、进程句柄和该 Job 的成员关系，
再次核对后只收回本 Job。记录 auxOK=true、forced=true，不能说所有 Job 自然退出。
应用的实际退出及两路 EOF 均在 63 ms；这两个观测点 Active 均还为 1，
78 ms 自然归零，不推测该中间快照的成员身份。

## SHA-256 索引

| 项 | 值 |
|---|---|
| FS-GENERATED | `56CC9FB4208408E0B1FA52E86A8834DE802784E081809CCB55C4080A3F1FED02` |
| FS-LINK-INPUT | `445E1829586D7A480447B6D2FD2F9B1624D5F7AE0C9BB3EE2E65BB36627CD721` |
| artifact.d | `5EF83B6C51AFDFDE1A519B23BDA7CDC349D4DB5289CCED62C34474EB92712495` |
| artifact.exe | `48834AB815F503EDB9540FAFBD54A0A3584A04EE2A1B579B9CCE3A8709722DA6` |
| artifact.json | `EE5C5361EDFF15EB8CB0F1ACE75FA34B77C42E9DB5DFFFC95D1EB199B6978414` |
| cargo.admitted.json | `231822721B4289DDFDE049F1FDE38A90197BCAC02AAAC5CE52CDA1B8A35B7CAA` |
| cargo.err | `1166E6D4FD939FA84940B953E52B6C7F3022623F8FA10491A3B253FB1B478E0B` |
| cargo.json | `7A5EEF105ABE3A7FB4644DF8F0813550658D9175EA98B81944F7108F736B0823` |
| cargo.out | `405F90F0FF73330B78213DC1E7C168265532926F5B621E7F4B2DF5E48D474A3B` |
| cargo.start.json | `F0D3BA1CE292657D01F63A95A5D5D340D06498E5BD88595FA6DDC9FFB338D77C` |
| cl.admitted.json | `200829785CA8590B30FA4DEF28BDBF7072D2AC8339844EA1A824F51841CF515B` |
| cl.err | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| cl.json | `033001995183578229CF56DC01546E9810175CC582B0A82D870801A6D0B8E49F` |
| cl.out | `BF42D5BCD13BB41E220873448C1C8A4853F8F23BC2DC2D47D00C523665DBCBA4` |
| cl.start.json | `5A33448921A059E1083368688990E59A747A9DE52FB1ADACAA716355723CD743` |
| entry.json | `D6A3A97F925DAE85DD0E7DBD4F47B23A74AE0DF62FB9364A6E55B2E38F036312` |
| gate.ps1 | `32BB584BA765DF15B5807DA7F261164AC6C5772E44B95BFFB75051A58440F924` |
| inputs.json | `77A1B4532CEBF4FED19E82728750532E9A6AC3D2F862F3914AFFCB8AD98ECC8B` |
| ledger.admitted.json | `E162F33B1F3A70479E911D1EB39288CBA8787F0E6F62115F1C869209EBD74FAE` |
| ledger.err | `0711A46D570C4E58E832AF55573D90174B506F4B3E9630C854779129ED2B6AFB` |
| ledger.json | `2B00A2402029DDECE26E1E2A11742C72144A89858C62D60D02DACAA22B0B391D` |
| ledger.out | `0E55092AF0746630C98D1B2E0D960617C33F8EA7B55739FD18CB7CD5342A28CA` |
| ledger.start.json | `3FDEE12EE6D822C084AF1094A3C9385E4EF8E79391886BA1F2DD5EC80CF35C18` |
| link-inputs.json | `233DC4BBADDC80B5883F7E26DE98DFE8EB3F6E4D8D7AD1865E6D9C8963832F14` |
| link-only.json | `7BD2C97103E59CC22831CD815267119879F200DF687526D7439C219825332450` |
| link.admitted.json | `2F38966589A857E852486124BCDA6A5534466BB4CB069E8E2DCCCF23C5F0B92A` |
| link.err | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| link.json | `936C71AC7C03225F21A437D6498221DA86D8739486304DC40A4180CA7F8F17AE` |
| link.out | `396F209EDE9E30318F068B7DB94789D849B36E45173A2697C3CB5F89FDC49A20` |
| link.start.json | `58943D9F78945AE9415247AEC57402DEE56C0FFE0467A501632BF37566522C62` |
| pair/checked.exe | `2F323BED39CE3D54B461566247BF96FC78F78DDAE5A9743FC857EB84C991CB0D` |
| pair/entry.obj | `D5AF7FB1218311FA7C635917D5300400186FC6162F613D37002C91C904746CE9` |
| pair/input/main.wang | `677AF69C0072715557AB6A55C5DDA040562801E710FDA2F177045ACC8B8F6BD6` |
| pair/input/wang.toml | `3A49EA25B53A818AF99018D81E279E60820EA8EC670902D131C7D81DD2B0FC26` |
| pair/log.obj | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| pair/stack.obj | `C318B20DC812EAC3CB080060CF86C09A3917ABFC39A86D4FC4594A293244D1AB` |
| pair/sync.obj | `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942` |
| pair/types.obj | `BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E` |
| result.json | `D9A0A59F0EEB1DCC27079EF9740B05EB6D65712D024328A3CC7D43171223AB21` |
| stack.json | `1CBEBA109D9BEB3CDEC885C5D61AE3E875C9B8C438A329CE79A1F6417E94F885` |
| started.json | `434461E1BF832232803AB35A7B008D5365E8B69A83D7F7591F2AB98692BC89CF` |
