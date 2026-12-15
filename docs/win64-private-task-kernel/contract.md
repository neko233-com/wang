# Windows 任务内核契约 · WK1（私有设计，未实现）

**冻结对象：** `f9ee1da753c0c5a8c50d52535356e410b382d7dd`，tree
`15b1aa98dc3f33b89ef1605d3e855df45bb7e3e1`。
本组只规定下一次实现的接口与拒绝边界。没有选择器、运行时、COFF、语言、
ABI、默认开关或验收进度变化。上次只证明抽取 134 行后源码文本展开相同，
未证明编译结果相同。以下 WK 名称是待实现的翻译单元内部契约，不是可调用的导出。

- [设计：执行器、锁、线程与故障](design.md)
- [装配、分工、验收和回滚](migration.md)
- 基准：[coroutines R4/R6/R7](../../openspec/specs/coroutines/spec.md)、
  [受检 Join 语义](../resumable-task-join.md)、
  [所有权](../../openspec/specs/ownership-memory/spec.md)。
  语义以检查器、VM 和相应规格为准；当前平台偏差见设计，不能因共用源码默认为已对齐。
- 历史点：[W4/W5](../win64-case-v2-deadline-receipt.md) 和
  [Serial V1](../win64-private-s3-v1-verification.md) 分别属于不同提交和映像。
  都不是 WK1 的通过证据。

## K1 · 同一所有者，不同执行策略

Windows x64 MSVC 的一个本机映像只有一张任务登记表、一个父子图、一个休眠索引、
一套终态发布、一个 256 帧计数器和一套排空义务。只编入一个执行器。
执行器负责调度已经就绪的工作，不能决定谁是父任务、谁可观察结果、何时退票、
错误是否可恢复。已有工具链和语言能力门独立于代码可见性。

| 身份 | 建立与生存期 | 不得转化为 |
|---|---|---|
| Task | 经验证的具柄记录，登记后本进程内保持有效，允许别名和重复 Join | 线程、队列节点、可重用 ID、自动回收证明 |
| 父债 | 只有已证明的链接入口，且当前 Task 非 detached，才给该父增加一次 children | 普通 Launch、同 token、同 Channel、同 worker 或传收到的句柄都不自动链接 |
| 物理排空义务 | 已提交普通工作、已登记的帧、入队的定时器各一份；驻留的空闲池线程不是义务 | 后代数量、case 有效性或域内静默 |
| 帧 | start/park/ready/execute/rearm 共用一份 admission 与容量；等待期间没有 worker | 一个 PC 一份计数、挂起线程、第二个阻塞 Join |
| 激活租约 | 一次，由实际接收交接的执行器建立，Wang 返回时失效 | 可传给别的任务的凭证、OS TID、case epoch、V1 token |
| 调用域 | 仅 W5 所在的显式私有测试协议，reservation → 绑定 → R 与 N 均成立后脱离 | 任意普通任务、未确认的租约或进程所有工作 |

保留普通 `Launch/LaunchWith` 不链接、`LaunchScoped` 链接、`LaunchFallible` 链接且可失败、
自链接受检普通零参叶仅可失败不链接的区别。具柄 worker 内登记续体或定时器按现有
受检父子关系记账；顶层、无句柄启动不借用别人的域。全局成功排空继续包含
丢弃了返回句柄的工作。未证明路径在原拒绝点拒绝；禁止将不支持的任务改成同步调用。

## K2 · 载体与所有权

仅 Win64 内部。下列为设计尺寸和编译时必须验证的约束，不声称已实测结构大小。
源位置均相对 `crates/wang-aot/src/`。不改变 Wang 的值布局、序列化、热更、包 ABI 或
现有导出签名。不得把内部记录或指针持久化。

| 载体 | 冻结约束 |
|---|---|
| Task / Frame | 沿用 `runtime.c:1900–1988` 的 FsTaskRec、FsResume、FsResumeDelivery 和原条件扩展。内部简称 T、F。Windows 字宽 8，枚举/计数依原字段；不靠未声明的 padding、强转 Hosted 的 WTask/WResume 或零初始化假设。 |
| 普通上下文 | 参数个数 + 4 个 64 位槽，偏移 0/8/16/24/32，共 40 字节；raw thunk 一参，不能按 packet 释放。 |
| W2 packet | 原前缀 40 字节 + 编译器配对的 entry 指针，共 48 字节；(packet, run:i32)，run=0 仅清理，run=1 允许执行。编译器判定槽的 RetainArc、MoveArcNew 等，C 不看位值猜析构。 |
| 受检帧参数 | F.slots 开头为基址而非 F 本身，18 × 8 字节；捕获 0..3、spill 4..15、初始化掩码 16（偏移 128）、action 17（偏移 136）。4 个捕获、12 个 spill、8 个 PC。 `runtime.c:25–122` 是目标/边/循环预算的唯一解码。 |
| 普通恢复 | 原 (slots, pc:i64, delivery:i64) → i64；0/1 为 Join 投影，2 仅 release；当前 PC、初始化掩码及边全部核对。普通回边只扣一次预算，选定目标槽在扣减后解析。不得把 action、delivery、PC、业务值混用。 |
| 本地 deadline | 仅指定的 producer 布局 PC0→PC1。PC0 输入 0，正 action 为 int32 位型无符号扩展后加一（1..2^32），不是 Task 句柄；运行时登记成功后自行写 slots[15]，不再当作普通 spill。 |
| Serial V1 | 普通帧首部，10 个低槽 4..13；14 为 signed i32，15 为 kind，16 为 live，17 恒 0。13 字 stage 独立于快照。只在此模式检查 T、F、FsSerial 各 ≤256B，复用既有分配档；池节点不得挤入 F。 |

普通 raw、packet、三参恢复、五参 serial 的回调不能相互转换。图记录不接管由
`runtime_types.c` 和 `ownership_runtime.inc` 实现的 Arc/弱引用/Arena。只释放实际获得、
到该位置确已初始化的所有者。raw 上下文、捕获所有权与 Task 的进程期登记是三种生存期。
无新增句柄回收或零分配承诺。

### 交接点

1. 校验静态 launch、参数顺序、目标身份/掩码和需要非空的槽；失败不运行工作体。
   受检恢复在最后一次读取后才 retain，回执为 0 时由生成端回滚；非零只由帧最终释放。
   raw 不是 packet，缺少完整回滚的路径不能凭重构获得额外释放权。
2. packet 在进入 consume 时即转移，包括无回执失败；交接前由生成端释放，交接后由
   配对 thunk 执行或跳过，释放恰一次，然后归还 packet。借用 token/Channel 不转移所有权。
3. 没有回执：无可见 Task、父债、队列或物理计数；已经获得的 reservation 直到回滚完才退。
   能返回受检失败回执时，失败通过真正的 Task 发布；未入场不减物理计数。
   达到 256 帧时，下一次合法注册返回已失败句柄，释放已交接捕获，不执行 body。
4. 已入场：不可按“未交接”补救。就绪分发失败或入场后取消只有一个持票者执行清理。
   release-only 回调不需要在当前 TLS 中伪造目标。析构、用户工作体、测试报告不在任何内核锁内执行。

## K3 · 一次性调度、终态与清理

| 当前权利 | 动作 | 唯一后继 |
|---|---|---|
| 受理 | 绑定合法捕获、父债、容量和 pending | PC0 Start、选中目标的 park，或立即 ready |
| park | 同一 G 锁内判断自身取消、祖先环、目标 done | 双向 target+dormant 链；已完成、环或已取消不入链 |
| 双链在册 | 目标终态或等待者取消，只有先取得完整双链者可摘 | 前者冻结真实结果进 ready，后者进入 discard；另一路不再拥有 F |
| ready | 再检等待者取消，移交执行器 | 独占运行权，或未入队的持票者负责 discard |
| active | 校验当前 PC、回调角色与送达，消费一次；在锁外执行 | 清空上次激活后同票重挂，或唯一 dispose；旧节点和栈不再可见 |
| dispose | 锁内撤下活指针，锁外调用配对清理并归还存储 | 重新入 G，最多一次释放容量，登记本体结束；移交 ready 和余下账务 |

- 等待者取消只撤本帧，不写被观察目标；目标 Failed/Cancelled 不等于等待者收到取消。
  已完成目标与刚被唤醒两路必须保留相同 Completed/Cancelled/Failed。Waiting、Start、
  Cycle 不是终态。只有原三参 Join 在消费时把成功投为 true，失败、取消或祖先依赖环投为 false。
- 只有 body_finished 且 children=0 才能在 G 内一次性发布。先固定失败优先于取消、
  最后才成功；领取全部 waiter，冻结送达，标记 done，按需认领私有 N，解开父链，
  只向真实父归还一次债和聚合结果，再沿无工作线程的祖先继续。不得取消无关兄弟。
- 出 G 后派发领取的 ready，不能在 G 内运行生成代码。每份 ready 在被转移前已有自己的
  排空义务；派发回调不是一次新注册。普通计数按原路径在清理结束后释放，允许有独立
  pending 的 ready 列表继续转交；timer/Case 按各自后置确认退票。内核进程排空不是域确认。

## K4 · 互斥的私有证明

**W4/W5，FS CaseV2。** 仅 `task_packet_fs.inc`、`case_domain_fs.inc`、
`case_linked_fs.inc`、`case_deadline_fs.inc`、`case_frame_fs.inc` 的已证角色。
普通 packet 模式 4/5 与 V1 token 无关。root epoch 与当前角色在 reservation 和 transfer
各验证一次；父是受检 worker 时再查真实 Task、worker、frame 身份。W5 只允许
`wang_case_resume_deadline_v2(entry, ms)` 的单根单站本地 deadline；PC0 产物是另一个独立
定时器票，允许父本体先退。R 是本体、清理及相应物理记账完成，N 是终态唯一发布者
在 waiter 派发后对相同 epoch/claim 的确认。二者可先后到达，不可相互代还。
域为空还要求 reservation=0。正常成功保留全局 drain；同步首错仅关闭本域、
不写共享 token，按原单个绝对 5s 截止判定；超期或失真走 Stop 86，不启动下一例。
Task.Done 不是 Quiet，域结果不是 CLI 可信回执。

**Serial i32 V1，FS 普通 main。** 保留
`wang_task_start_serial_i32_v1`（9 字）、`wang_serial_enter_v1` 和
`wang_serial_consume_v1`（各 6 字）。五参回调是快照、signed PC、操作 0x5310、
不可重用的非零 token、stage。先以 TLS、真实任务、帧、代次、回调和 await ID
核验地址；未通过不得读写来参指针。每次激活 enter 一次；仅 PC1/PC2 有终态，consume 各一次，此时 stage 仍为空。
consume 只关闭逻辑送达；旧 observer pin、旧布局和结果保持到锁内原子提交下一代，
或旧代唯一清理。PC0/PC1 的 action 为 0x5301/0x5302，叶返回 0x5303，PC2 正常 Stop 为 0。
-1 是协议拒绝；已有取消或 body_failed 的退出仅清理，不能当作成功。scheduler pin 在真实终态和父账完成后才退。叶不进句柄登记表。
低槽只含已验证 int32/bool，Channel 只借用，无生成析构。前置失败不可部分切代。
按此装配合同，两私有模式不得共装，不存在 CaseV2 serial、Hosted serial 或任意 await 的授权。
