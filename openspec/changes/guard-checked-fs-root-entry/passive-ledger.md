# 私有 ENTRY_V1 被动清账行（源码候选，未运行）

目的：把[0 ms 正常退出](entry-validation.md)和[60,001 ms 拒绝](deadline-boundary.md)未能区分的事件分开证明。
这里只描述受检单 Task.AfterMs → 观察者的**一例待验路径**。没有把测试权限带到实际 CLI、原生缓存、
已发布对象、Hosted、普通 main 或其它图上。此前两个程序都没有发出过本行。

## 两个不混用的输入身份

沿用 test-only `linker/coff/checked_fs` 的独立对象哈希和原闭包验证。无额外入口/导入白名单。
普通 ENTRY 仍用原 18 项和原参数，观察版使用同一顺序后追加第 19 个 `fs_root/ledger.inc`。
原 selector 的 18 项顺序为 `assets.rs::ENTRY_INPUTS`，包含实际选中的 `runtime.c`。
前缀为 ASCII `wang_fs_root_input_v1_`。依次将前缀、对应的完整参数串（下列单行，末尾等号也计入，
但不含最终标记、输入路径或输出路径）、每个相对路径和该文件的原始字节各自按
`u64le(字节长度) + 字节内容` 写入 SHA-256，附加小写十六进制结果。

```text
/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_FS_ROOT_INPUT_MARKER=
/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_PRIVATE_FS_ROOT_ENTRY_V1=1 /DWANG_PRIVATE_FS_ROOT_LEDGER_V1=1 /DWANG_FS_ROOT_LEDGER_INPUT_MARKER=
```

当前 Foshan 工作树静态计算（含实际换行，非对象哈希）：

- 普通 18 项：`wang_fs_root_input_v1_2b019240d92e07215d4138554784d82da76e643fe69f0c3ce1352c780806dd64`。
- 观察 19 项：`wang_fs_root_input_v1_78f01ef0a0d40fd4a79abeb9fee28730db2a62d4ba89e80af9f0dc13b7777558`。
- 追加文件原始 SHA-256：`D374CB8F7ACC8A5C27E2B31ACD25E02660CB1E152FD02BB28E24282BB5878315`。
  Types 独立 6 项仍为 `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`。

七份原 .inc 加入了双宏条件块，不能借用历史 ac2c… 标记或其 ENTRY 对象。
仅以文本去掉新增双宏块、保留 startup 普通分支，七份文件均与修改前的本地原始字节 SHA-256 一致；
这不是编译结果相等的证明。仅在观察版启用专用标记，且禁止同时给出普通标记参数。
两项 ignored 测试显式选择自己的类型；观察版先用同一对象及真实二进制哈希检查它不能冒充普通版本，
再验证自己的输入和真实可达闭包。无新运行时开关或持久化查找；禁止观察版使用 cache 参数。

## FSL1 协议与通过条件

仅复用原 G 临界区，在已有操作及其身份核验成功后记事实。根代号从真实签发点绑定；涉及服务的事件
复核当代服务 epoch 与 owner，涉及 worker 的事件复核同代 worker 和原 turn stamp。记录中不存放
句柄、任务、帧或回调地址，不重读已释放记录。记录结果不参与调度、归还、判断成功或选择退出码。
仅当真实正常结清、生成的 main 返回且返回码与 root 记录吻合，才在锁外向原 stderr 发出一次
定长 ASCII 行。无新等待、重试、授权、文件、网络、回执线程或任务参数输出。正常状态下不发出
用户数据、路径、线程标识、句柄或时间。输出缺失、截断、重复和额外字节均由外部判为不满足。

期望的唯一 stderr（51 B，最后是 LF）：

```text
FSL1:T=11,F=11,R=11,N=11,P=1,J=1,W=11,S=11,D=00000
```

前十四位是事件次数，0 未见，1 恰一次，2 至少两次，不回绕。各对记录有各自的因果顺序，
不约定服务与 worker 谁先退出。

| 字段 | 实际记账点 |
|---|---|
| T | 真实服务代已接纳、加账并完成入队；同代服务在摘链、释放、终态发布、通知清空、核债并扣减后 |
| F | 真实获票并通过捕获核验；释放回调、释放存储、终态发布、核债后才扣减获票帧 |
| R | 操作系统接受线程、实际句柄与 stamp 绑定且通过交接；真实返回、原收据复核、take 到 SPENT（不是线程退出） |
| N | 观察者原始通知责任明确；经过该 receiver 的 SPENT、空批次、真实交还及原 custody 扣减。换手不是新记一笔 |
| P | 真实未完成的目标、等待者的两组链与反向链接均已核实，PC1 挂起成立。不是基于耗时的判断 |
| J | 受检 worker 对真实 Join(true) 完成唯一 claim，不由 stdout 倒推 |
| W | 根在 G 外对原 worker 线程的 WaitForSingleObject 返回 WAIT_OBJECT_0，回 G 复核后；同一原句柄 CloseHandle 成功后 |
| S | 同上，但针对独立的服务线程及对应 epoch，并非等待定时事件或收到唤醒 |
| D | 正常结清后的五个实值非零指示位，依次为 deadline_active、live_resume、outstanding_v2、notice 或 request、pending_workers。0 表示无余额、1 表示有余额、2 表示缺快照；不是用前面的数字相减 |

这份 N 是该单观察者的通知责任，不代表其它图上从未出现的通知形式；R 与物理退出分开。
D 是原结清检查之后的快照，不能替代任何退票、发布或者 OS 事件。

## 待审一次性验证范围

1. 唯一项目为 `crates/wang-aot/tests/fixtures/private_fs_root_ledger_v1/`，沿用前述 0 ms 程序，只改 interval 为 1500。
   `main.wang` 255 B、LF，SHA-256 `07F2D17887DE5813E07C5673B5B9D95E311593D06BFA102D1189421EA51D5183`；
   `wang.toml` 47 B，SHA-256 `3A49EA25B53A818AF99018D81E279E60820EA8EC670902D131C7D81DD2B0FC26`。
2. 在另行批准的独立受控 Windows 组中，仅新建对应的 19 项观察 ENTRY 和当前私有测试镜像，
   分别核对栈与 Types/Sync/Log 真实身份。精确选择
   `--exact linker::coff::checked_fs::tests::fs_root_pair_link_observed_source --ignored --show-output --test-threads=1`，
   唯一链接，不运行旧应用。仍由外部指定独立输入目录和预先测得的 ENTRY/栈 SHA，检查当前 PE 身份。
3. 唯一新程序无参、空目录、15 s 硬截止、恢复前确认归属、双 EOF 且自然 Active=0。
   根退出 0，stdout 精确 `42\n`，stderr 必须逐字节等于上述行（SHA-256
   `F3BAF66B777085C82303977E52A99FDF2A44816AE52F11E179657CF47A8430C4`）。
   1500 只是源码中请求的延迟，若发生先完成后观察而 P=0，即使 42 和其它字段均正确也不算命中。
   不根据时间认定已挂起，不延长时间重试，不据此宣称取消、错误清理或默认可用。
