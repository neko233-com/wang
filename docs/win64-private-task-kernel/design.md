# WK1 · 内部调用与执行器

本页是[契约](contract.md)的设计约束。名称表示未来同一翻译单元内有静态类型的函数，
不要求增加导出、函数表、可配置运行时、线程本地 ABI 或另一份调度器。

## 一次交接

- `Work(kind, task:T*, frame:F?)` 按值描述一次调度权。kind 为 Raw / Packet /
  Resume / Serial；前二无 F，后二必须 F.task == task。原始参数归 T.ctx，
  续体槽归 F，Work 不复制槽。队列保存独占调度权，不保存提交栈地址。
  FS 可按已选 trampoline 和传入 T 或 F 还原 Work。池节点独立于 T/F 的布局和休眠链。
- `Activation(work, role, pc:i64, worker_id:i64, open)` 是接收栈上唯一、不可复制的租约。
  role 区分普通、packet、Join、deadline-start、deadline-join、serial-parent、serial-leaf；
  非帧没有 PC。由真实 Work 与图中已核的入口推导，不由调用者指针、worker_id 或任务名指定。
  唯一性来自双链摘取/队列出队和独占转交，不凭可重复的 PC。角色不支持即拒绝。
  不往普通 T/F 增加世代字；Serial 仍另验真实 FsSerialLease 与非回收 token，
  Case 仍另验 epoch、claim 和实际 T.thread 等原有证据。
- `Batch(ready, discard, notify?)` 为本次图变更的独占摘链结果；notify 仅 CaseV2
  的 FsCaseBatch。传出前保存 next，移交后不得读原节点。普通 ready/discard
  只走一条路径。重挂可能立即被其他线程领取甚至释放。

### 调用表

`Status` 和 `Fault` 见下。表中 G 为图锁；locked 返回仍持 G。
公共图入口使用现有生成调用签名；以下均为内部调用，指针是已验证借用，非语言参数。

| 调用 | 入口与返回契约 |
|---|---|
| `wk_exec_init() → Status`、`wk_exec_prepare(kind) → Prepared 或 Fault` | 锁外。初始化锁与 TLS 资源要一次发布；预留必要的节点，不发布 Task。失败不产生 worker。 |
| `wk_exec_submit_locked(work, prepared) → Accepted 或 Rejected(Fault)` | G 内。接受后节点归执行器，拒绝后没有可见队列项或待执行线程；Prepared 仍归调用方，出 G 后销毁。不得同步执行 Wang。 |
| `wk_run(work, worker_id) → void` | 执行器只调用此内核入口一次。先过 G 发布屏障，再核实际任务、角色、PC、frame 未在双链、取消与许可。失败转本次已入场收尾，不再尝试启动。 |
| `wk_exec_enter(activation*) → Status`、`wk_exec_current() → T? 或 Fault`、`wk_exec_worker_id() → i64` | 建立真实 worker TLS，回读必须一致才允许用户调用；激活期间 current 唯一，角色由激活持有者掌握。API 不能凭空构建激活。 |
| `wk_exec_leave(activation*) → Status` | 对成功进入的激活恰一次。消费取消标记，核对并清 TLS、失效租约，先于重新曝光 F；失败不可复用该 worker。Serial 的验签、撤销借用指针、清 TLS 与提交维持原 G 内顺序。 |
| `wk_arm_locked(F*, T*, Batch*)`、`wk_finish_locked(T*, Batch*)` | 仅内核可登记目标、冻结终态和领取双链。执行器不得直接操作 waiter 或把 delivery 改成 bool。 |
| `wk_flush(Batch*)` | 锁外处理 discard 和 ready；再次调度也经过 prepare/submit。收尾产生的新 ready 一并转交；匹配批次把 notify 交唯一发布者，按原后置记账顺序在 G 内确认 N；不替调用者提前退 R。 |
| `wk_exec_grow_before_block() → Status`、`wk_exec_wait_locked(key, ms:u32) → Woken / Timeout / Fault`、`wk_exec_wake_locked(key) → Status` | 先锁外提示，重新查谓词。key 绑定一个图、通道或选择版本的锁及等待原语；等待原子放锁，返回前重获。FS 轮询由适配器放锁、Sleep、重获；事件路径另列。唤醒不是条件成立。 |
| `wk_exec_alloc_zero(bytes) → ptr 或 Fault`、`wk_exec_free(ptr)` | 成对、锁外、同一分配器；不得混用堆。G 内已有 FS 的裸 POD 分配/归还特例限静态已证、无回调且不重入锁的 unlocked 原语。 |
| `wk_exec_note(Fault)`、`wk_exec_report(bytes, len)` | note 只保存定长值，不分配；report 锁外走原诊断目的地。二者都不能代替任务终态或域结果。 |

普通提交在 G 内保证父债、登记及计数在 worker 越过发布屏障前完成；对已有预约，
保持原 transfer 先扣父债、拒绝后按回执类型回滚或真实失败的顺序。
G 内接受后不得再有使提交整体撤销的可失败步骤。入场后 TLS 安装失败不调用业务，
由当前持票者撤出；raw 缺少配对析构证明时，必须保留原错误边界并阻止扩大适用面。
不得把已提交后 CloseHandle 失败解释成未创建线程。对同一工作，内核在锁外调用一次已选 thunk；
普通返回仅说明本体结束，帧返回 action 还须在 G 内核对原图和取消。W5 在 PC0 真正退出激活前
创建独立 timer；服务只取登记快照。普通 Join 调用方只观察状态，不等待或关闭目标线程句柄。

## 线程与锁

| 约束 | FS | Hosted x64（未来接入） |
|---|---|---|
| 线程策略 | 就绪后 CreateThread，真实句柄属于当前执行；归还/重挂前撤下并只关闭一次。 | INIT_ONCE，独立 FIFO。新入队且无空闲时按当前低水位 32 扩容，阻塞提示按存量策略增长，上限 1024。无消费者且首 worker 创建失败，必须拒绝而非挂空队列（旧 `runtime.c:4136–4160` 的风险）。 |
| Thread.Id | 主线程 1，worker 从 2 发号，跨 PC 可换线程。 | 主线程 1，池线程创建时确定 ≥2 的逻辑 ID；复用同一线程必须保留同一 ID。空闲存活允许。不得用 OS TID 或每 Task 发号。 |
| 上下文 | TlsAlloc / TlsSetValue / TlsGetValue，保留 fs_cur_task 与真实 T 约束。 | worker 身份常驻；每工作设置真实 T，清零本次 cancel_pending，退出带回请求后重置二者。线程复用绝不携带前任务取消、失败、父债或案例上下文。 |

R7 不保证某个任务跨 await 保持 ID。主入口拥有同步调用栈；空 TLS 不授予
root 准入资格：W5 必须同时具备 fs_case_tls 中匹配非零 epoch、无当前任务、正确阶段及角色。
detached 仍是 worker，服务线程、入场失败和 release-only 都不成为测试根。
测试根失败锁存仅在原同步栈消费；worker 只使用自身任务的失败/取消边。
`runtime.c:4426–4435` 的 pending 判定必须保留等效投影；不可将 root epoch 自动复制到 TLS。

- **G**：FS 既有 heap gate，Hosted 只用一个图门。保护所有登记、取消、父链、计数、双链、
  终态及激活所需的图变更。不并存旧的 task.mu → pool.mu 语义域。
- **Q**：仅执行器队列。允许 G → Q 提交；出队及扩容在释放 Q 后方可进入 G。
  池中等待取活只放开 Q，不持 G。Join/drain 读图谓词，用 G 的条件等待，不等整个池退出。
- **C**：单通道；双通道按数值地址递增，相同地址只取一次。C 与 G/Q/S 不嵌套。
  满/空后先出 C，再查取消、请求扩容，回 C 重验条件再等待。保持 FS 1ms 重查、
  池阻塞通道与 Join 5ms 重查；不要把时间片当作业务截止。
- **S**：选择器版本锁。先记版本、查取消、同锁序取两个快照、再查取消，
  最后仅在版本未变时进入原子等待。左侧优先，closed 也就绪，不消费数据。
  通道更改出 C 后脉冲；取消仅可 G → S 脉冲，无 S → G/C。S 和 Q 不嵌套。
- 图操作持锁时禁止运行 Wang、用户析构、Arc drop、生成清理、日志或任意回调。
  这不改变图操作之外既有 I/O 自身的同步；私有观测点不是执行任意外部代码的许可。
  等待默认不得持锁；除原子条件等待外，唯一保留的特殊 join 见下。

### 截止服务

只在已准入的 FS 路径实现 `wk_clock_ms() → u64`、`wk_service_start_locked() → Status`、
`wk_service_pulse_locked() → Status`、`wk_service_wait(event, ms) → Woken / Timeout / Fault`
和 `wk_service_join_stopped_locked() → Status`。单调 GetTickCount64，自动重置事件，
一个有效服务代。信号清空意味着旧服务永久退出 G；这时才允许在 G 内等其真实线程退出
并关闭句柄，防止新旧服务重叠。等待事件不持 G。不能用池或每 timer 一线程替代。

队列按绝对到期时间插入；取消可在非队首，先扫描并唯一摘取，再看最早到期。
重算时钟后才睡；更早插入、取消均脉冲。已入列的 timer 在终态与 ready 转交以后
才减 active/pending。动态范围 0..60000ms，256 名额独立于帧；越界、满、服务不可用
分别为 1/2/3，仅有真实失败回执才能查询原因。服务等待失败按原路径领取剩余项并发布
不可用。W5 使用登记时的 owner_epoch，服务不继承当前线程的域；外部项不参与域退票。

## 不可被机器字吞掉的错误

内核返回 `Status = Ok | Fault`；`Fault(site, source, code:u32?)` 区分 Win32、HRESULT、
CRT、内部不变量。按 API 定义核 BOOL、失败句柄哨兵、TLS_OUT_OF_INDEXES、WAIT_FAILED；
仅有 LastError 契约时立即取值。TlsGetValue 的空值须区分未设置与失败。超时是重查条件，
不是业务失败。HRESULT 看失败高位，非零成功不是错误；不为此引入 COM 或新导入。
CRT 仅在有定义时采集 errno；无可靠代码时留空。只保留首因，清理故障另记。
未准入的 OS 导入不得偷偷加入 FS；缺少诊断原语时只记 site 和 source。
不能证明 TLS/唤醒/退出安全时禁止误报成功或重用；未定义的恢复策略阻挡切换，不自行选定新的退出码。

通道结果为 `Sent | Value(i64) | Full | Empty | Closed | Cancelled | Invalid | Fault`。
容量按原 1..1000000，FIFO；有缓冲先取尽，Value(0) 不等于 Closed。TrySend 不可写
返回 false，TryReceive 空投影 0，ReceiveOr 无值用 fallback。仅现有接口层投影，
不新增公开状态。通道或 token 引用只来自原受检分配器；不得把既有 CRT WToken 的 LONG 指针
直接读作 64 位标志。适配层只按本模式真实布局访问，图内序列化取消与观察。
下表是**保留的差异**，不是推荐统一后的定义（VM 见 `crates/wang-core/src/builtins.rs:170,210,1139`）：

| 边 | FS | Hosted | VM |
|---|---|---|---|
| 已关且空的 Receive | 返回 0（1823） | wang_runtime_error（3728） | RuntimeError |
| 已关的 Send | wang_fail 后沿原边（1778） | wang_runtime_error（3688） | RuntimeError |
| 对非当前祖先的已取消 token 执行 ThrowIfCancelled | 标记当前 Task 请求（2737） | 只再查当前任务链（3835） | 报错 |

统一行为要先决策，再分别覆盖成功值、已关、取消、测试 init/body、普通和可失败 worker。
`lib.rs:3978,4036` 当前发出取消检查，不等于 `:2491–2542` 的任务失败与测试首错清理。
未证明失败占位值不会继续求值、只清理已初始化 owner 之前，不能只改 C 返回码，
不能吞错、把 Closed 归为通用取消，或把进程退出替换成可恢复成功。
