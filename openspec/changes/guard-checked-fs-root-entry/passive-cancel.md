# FSL2：受理后由源码请求取消（私有源码候选）

目标是把请求、通知和终态分开验证，而不是从 `Join(false)`、根返回码或短耗时倒推。
[已实测 FSL1](ledger-validation.md) 仍是独立的自然到期与双索引挂起证据，本次不覆盖它。
这里没有编译或执行结果；不是新授权、生产开关或允许重用旧 FSL1 对象的声明。

## 仅三个观测点

在原先两个私有宏均为 1 时，另设 `WANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2=1`。
仅 `fs_root_authority.inc`、`fs_root/ledger.inc` 的条件源改变 C 侧。复用原 G、root generation、
原计时任务身份和 service epoch；不新增锁、等待、回调、时间探测或 OS 句柄查询。

| 字段 | 只有原逻辑取得下列事实，才在本次 G 内记录 |
|---|---|
| A | `fsra_cancel_locked` 再验证受检调用点、非空同一原目标、未终态、原队列之后，实际请求返回 WK_REQUEST_APPLIED、目标已 requested、request 已绑定原待通知批次、状态已进 FR_NOTIFY。迟到 false 和根错误撤权的单独保留路径都不成立。 |
| B | `fsra_posted_locked` 的源码请求分支已核对同一在途批次、无待办、目标 requested、无计时故障，已清 request 并进入 FR_NOTIFIED。**不是**调用者稍后的计数扣减、释放或 Close；原 D 余额仍须为零。 |
| C | `fsra_timed_locked` 已核实同代原任务、真实终态发布和本次服务通知责任的清空，标记 FR_TIMER_PAID 后，原任务同时满足 requested、terminal_cancelled、非 terminal_failed 且无失败原因。此时服务 claim 仍有效，并非对已释放节点的回读。 |

A/B/C 均独立饱和计数。B、C 不强加先后；行内位置是字段顺序，不是事件时序。只复用原正常结清、
生成 main 返回核验后的锁外单行输出；不从计数派生任何执行决策。T/F/R/N、W/S、D 沿用
[原协议](passive-ledger.md)。N 仍只统计观察者通知，不把新的 B 叠加到 N。
J 统计的是 Join(true)，不是 Cancel 的返回值。此处既不扩宽 root_sites，也不读取已丢弃的 Bool。

## 身份（含原始行尾）

沿用原 19 项名单和长度前缀；以下完整参数串在最终输入标记前截断，末尾等号也计入：

```text
/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_CANCEL_V2=1 /DWANG_FS_ROOT_LEDGER_INPUT_MARKER=
```

| 变体 | 静态计算的标记 |
|---|---|
| 普通 18 项 | `wang_fs_root_input_v1_b378409599d3e3c14e496a57af46114f7a88739778f7f2c811019c8289196c99` |
| FSL1 19 项 | `wang_fs_root_input_v1_1c974ebd7a3bfb8c9303934365fe159d5f4d8cf96490c6bef68493ff727dff2b` |
| FSL2 19 项 | `wang_fs_root_input_v1_7cbfc79d41f7198c10deadbfd05fbb2b55c15446c1e0e10b5bd6eb0aa5c6b9fe` |
| Types 六项 | `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7` |

静态文本投影：去除新增宏条件片段、保留 else，前述两文件分别还原为
`4C96CEDDD6BE6F83B3F4AF01089C8834BFCDF6F1BC245ABEC40C022838AEDC93` 和
`D374CB8F7ACC8A5C27E2B31ACD25E02660CB1E152FD02BB28E24282BB5878315`，
与前次原始字节一致。不表示编译出的字节相等；原始文件已变，三个现行 FS 输入标记都要重算。

## 下一次实测要求（未运行）

- 唯一样本 `crates/wang-aot/tests/fixtures/private_fs_root_ledger_cancel_v2`。
  main.wang 为 299 B LF，SHA-256 `677AF69C0072715557AB6A55C5DDA040562801E710FDA2F177045ACC8B8F6BD6`。
  wang.toml 为 47 B LF，`3A49EA25B53A818AF99018D81E279E60820EA8EC670902D131C7D81DD2B0FC26`。
  请求 30000 ms 的真实计时任务，注册独立观察者，再用原目标调用一次 Cancel。
- 只在另行授权的 Windows 私有组内编译同源测试镜像、FSL2 ENTRY。逐一核实所用栈、Types、
  Sync、Log 的原始输入与对象实际字节。仅 `--exact linker::coff::checked_fs::tests::fs_root_pair_link_observed_cancel --ignored`。
  验证真实对象不能冒充普通或 FSL1，强制代码边和保留入口均包含 `wang_fs_root_cancel_v1`，不放宽闭包。
  独立核 PE 后才可运行新程序。不运行旧程序，不使用持久化缓存。
- 新 PE 只跑一次，无参数、独立空目录，15 s 外部截止，进程自然 rc0、双流 EOF、Job 自然归零。
  stdout 仅 `43` 加 LF，来自实际 Join(false) 的业务分支。stderr 为以下 63 B 单行，末尾 LF，
  其中 P 是原观测位（实际 0 或 1，不能重复），只有读到 1 才能说本次实见挂起。必须 A=B=C=1；
  不凭 30 s 参数、时长、J=0、业务输出或 Job 清理推断取消。

```text
FSL2:T=11,F=11,R=11,N=11,P=?,J=0,W=11,S=11,A=1,B=1,C=1,D=00000
```

仍缺根失败时不同阶段的撤权、未明责任保管与异常退出证据，以及面向用户的统一受检
ABI/选择/缓存和发布配对。未批准默认、通用任务图、Hosted 或其它平台。
