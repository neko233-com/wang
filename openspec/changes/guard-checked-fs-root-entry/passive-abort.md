# FSL3：受理 T+F 后的根错误（私有源码候选）

承接 [FSL2 真实源码取消](cancel-validation.md)。这里定义另一条尚未执行的验收路径。
本次不是观察者错误、容量耗尽、超时注入或源码 Cancel。根必须以自己的首条错误返回 1；
结清了责任不等于把根改判为成功。

## 窄入口与生成物

- 唯一项目 `crates/wang-aot/tests/fixtures/private_fs_root_ledger_abort_v3`：
  `main.wang` 259 B LF，SHA-256 `A5554085A53E2EE19E1C2FC615ABEC6433695A1BE2FCEED1225ECD0ADD59116A`；
  `wang.toml` 47 B LF，`3A49EA25B53A818AF99018D81E279E60820EA8EC670902D131C7D81DD2B0FC26`。
- 普通 `RootPlan::checked` 仍只认原图，兼容缓存身份不变。唯一新域在
  `cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))` 内。
  只有 LedgerAbort 配对请求可以在普通 proof 缺席后独立重证，不从文件名或运行参数推断。
- 根只能有三条受检语句：不可变的 Task.AfterMs 正范围整数字面量、直接丢弃的
  Task.LaunchResumable（原 FnRef 和同一个目标）、终句内建 Panic 的单段可打印 ASCII 常量（1..96 B）。
  不认领额外前缀、别名、其它效果、插值、源码取消或混合后缀。沿用原 PC1 单槽 Join、无溢出槽的
  观察者检查。两个新诊断 ID 必须彼此及与原角色互异，且与 AST、缓存语句、类型、解析结果对应。
- 非空 After 和 Observe 回执之后才从 BODY 发出唯一受检 body_fault 调用，并用它的返回值直接返回。
  空回执保留原失败边，不能算已受理。复用原诊断函数及原 80 B 角色表，has_cancel=0，
  两个未用角色字仍为零。私有链接摘要另绑诊断域、调用 ID、实参 ID 和文本字节。无缓存读写。
  配对校验要同时确认 `wang_fs_root_body_fault_v1` 的实际生成代码边和被保留入口；
  `wang_fs_root_cancel_v1` 可存在于输入对象，但不能在这两个集合中。不得放宽旧支持闭包。
- 本次只允许全新 FSL3 入口对象，强制拒绝其在普通、FSL1、FSL2 下误配。
  对象未编译、未链接、未运行；不是 CLI、公用授权、Hosted 或默认选择。

## 独立观测

沿用原图锁、服务代号、工作线程交接和一次性权柄。观察不创建工作、不获取新锁、不改调度或退出条件。
原服务的 30000 ms 请求只是有限窗口，不作为已挂起、已取消或清账的证据。

| 字段 | 原路径已证事实 |
|---|---|
| P | 真实受理观察帧，目标等待链和休眠索引的双向链接均已核对。 |
| Q | `wk_fs_revoke_error_v1` 的原 G 内，已由真实返回边撤销授权（FR_BODY_ERROR、FR_SEALED、FR_TF、borrow 和借票代号清零）；同一存活计时服务的任务尚未请求、未终态、未被摘入 claim。F 仍处 FR_PARKED，两索引仍是同一非空头，T/F 各一、pending 两个、无交接/物理工作线程，尚未为错误批次记账。 |
| X | 同一 G 内对原目标的请求确实 APPLIED，requested 已置位，已绑定静态 fs_root_abort_post；不是源码 Cancel。 |
| Y | 上述专用批次实际排空，fsra_posted_locked 校验原持有者并清请求指针，wk_fs_end_post_v2 已扣该批次的 outstanding。不是观察帧通知，也不是物理退出。 |
| C | 同代原计时目标已持久 Cancelled，无失败或失败原因。不要求 C 与 Y 的先后。A=B=0，未冒充源码请求。 |

观察者不是撤权对象。取消原因原样经 FS_RESUME_CANCELLED 投递，观察者取得 Join(false)，
按源码打印 43 并可正常返回。不能把它改标成 Failed 或取消，也不能以此把根或原计时任务视为成功。
T/F/R/N 分别为服务、帧、交接、观察者通知的独立进出；W/S 分别验证原工作线程和服务线程的
真实 Wait 信号及随后 Close。D 是在原终态审计后记录的五个实际余额指示，不由加减推算。
仅在原 FR_BODY_ERROR、FR_TF 且无 Cancel 的结清点保存快照；现有 startup 必须已得
FR_ABORT_DRAINED 并通过 closed、生成 main 与原非零返回码复核，已报告首错，才在锁外输出。
计数不决定根的返回值。遇到 HELD、证据不符或真实竞争错过挂起，门禁失败，不补跑。

## 另行批准后的一次验收

新目标下仅离线构建 wang-aot 库测试镜像；CL 仅一次 /c，下列参数以末尾等号计入配方，
再接实际标记。仍核原启动栈与配套三对象。唯一私有 link-only 测试为
`--exact linker::coff::checked_fs::tests::fs_root_pair_link_observed_abort --ignored`。
必须先独立核新生成代码、完整输入、链接闭包与 PE，再在独立空目录无参数执行该 PE 一次。
各进程先入独立 Job 再运行；应用限 15 s，实际 rc=1、双 EOF、自然 Active=0。限时清理不算通过。

```text
/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_ABORT_V3=1 /DWANG_FS_ROOT_LEDGER_INPUT_MARKER=
```

预期 stdout 仅 `43` 加 LF（3 B，`0E55092AF0746630C98D1B2E0D960617C33F8EA7B55739FD18CB7CD5342A28CA`）。
stderr 仅以下两行，顺序固定，每行 LF，23+75 B：
`FAC5F202B791D12061DC7FF54800A3D2C2D097DEC5F6250FF7A80A56D5BDC944`。

```text
wang: root interrupted
FSL3:T=11,F=11,R=11,N=11,P=1,J=0,W=11,S=11,A=0,B=0,C=1,Q=1,X=1,Y=1,D=00000
```

## 源码标记和边界

沿用各自原输入顺序、长度前缀和实际行尾。原始文件已变，历史对象只属于各自原验证；
下表是本树静态重算，不是编译结果。

| 配方 | 标记 |
|---|---|
| 普通 18 项 | `wang_fs_root_input_v1_fe8e5f0630db74bdc9ec3c323abac92a20ad86781449d22db332c6006ca5decc` |
| FSL1 19 项 | `wang_fs_root_input_v1_b1c31886c3f9f28f3f1cacf0858a18fd8afbb471d996d32ecb2bce0a45be1996` |
| FSL2 19 项 | `wang_fs_root_input_v1_1c70c913c22a06e1dd8b9c7d600fd847d89f07977671570b10536b7879272208` |
| FSL3 19 项 | `wang_fs_root_input_v1_13d95bfe96c7393c48defeb696db712aab3a80978ee77b470cbcff32ab7a7bb8` |
| Types 六项 | `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7` |

静态投影去掉新宏、保留旧分支后，fs_root_authority.inc 以及 fs_root/entry.inc、ledger.inc、startup.inc
原始字节逐项与已封存 FSL2 相同；不声称编译字节等价。尚未证明 FR_EMPTY、FR_T、FR_TFC
根错误、保管故障、外部句柄、跨代复用或通用任务，也未解决向默认构建分发及持久缓存的配对。
