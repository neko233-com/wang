# WK1 普通 FS 截止票交接（未接线）

本模块仅是内部源码。基线 `1401631d59e0f1cd633e70bcb16a0682a106a23c`；
图接口对照独立候选 `3759927fc94281bc89edb2d7625276d4ac699952`。不改变
[原契约](contract.md)和[接线顺序](migration.md)。没有编译、运行或兼容性结论。

## 唯一入口的前置义务

- 仅普通 FS。未来同一 TU 中，先保留 `deadline_runtime_fs.inc:2–26` 的
  原声明（含唯一的 `deadline_queue.inc` 和原两项计数/队列存储），在
  WK1 图与执行器就绪后才用 `task_wk1_deadline.inc` 替换旧服务循环。
  不叠加两个队列或服务。旧 `runtime.c` 暂未改动。
- 真正的普通调用方需在锁外通过同一分配器准备零化 Task、可选节点及
  `wk_exec_init`、`wk_exec_current`。没有 Task 或没有入口权限时不传入本模块，
  无登记/父债/物理计数，未转移分配由调用方锁外清理。具柄 worker、detached、
  顶层只能由实际调用边识别。PC0 还要求同一次已认证激活和 `wk_duration`
  的合法请求，并在撤下实际 TLS **之前** 登记；本模块不解码 handle 或授予 PC0 权限。
- 持 G 的唯一登记方按真实父关系增加一次子债（若有），将新的进程期
  Task 插入原 `fs_task_registry`，不释放 G，直接交给
  `wk_deadline_submit_under_graph(task, node, ms, tls_ready)`。该函数
  消费这一次所有权和所持 G，返回时不持锁。入口保留的只有真实 Task 回执；
  无论成功或失败，不能再访问 node 或回滚已登记的 Task。
- **未解决的接线门**：现有 `fs_deadline_schedule` 首次 TLS 分配失败也可能
  生成 Failed 回执。必须先有独立证明，区分“图门可用、已证普通来源但没有 TLS 槽”
  与“未初始化或当前身份读取失真”。仅前者可沿用 `tls_ready=0`；
  `wk_exec_init/current` 的一般错误或空值不能当成已授权根，也不能擅改成无回执。

## 已登记后的路径

| 路径 | 所有者与退票 |
| --- | --- |
| 未入队 | 复用 `wk_timer_admission` 的先后与 1/2/3。真实失败经 `wk_finish_locked` 发布；锁外归还节点、移交批次。绝不增减 active/pending。 |
| 已入队 | 单调饱和到期值，原 FIFO 插入。每个 timer 一份 active 和 pending。提前或继承取消需脉冲；若脉冲失败且 G 未释放，只摘本次新节点，按不可用完成。 |
| 服务 | 仅已发布的服务代借用事件。先扫描非首取消，再按同一次时钟摘到期节点，未到期才在 G 外等待。超时和正常唤醒均重查；等待错误由本代逐一摘取并发布不可用，不重试等待。 |
| 唯一摘链者 | 锁外释放节点，G 内完成真实终态并交接等待者，锁外 `wk_flush`，最后才回 G 归还 active/pending 各一份。仅由服务在队空时停止，随后永久离 G。 |

`wk_service_start_locked` 须先确认上一代离 G 并完成 join，`wk_service_stop_locked`
即使关闭失败也不能重入；新代准入与全局 drain 仍需执行器和图主流程接线。
图上其他取消唤醒、TLS/句柄失真和不可能的所有权损坏仍须有外层故障策略；
没有唯一摘链权不得猜测释放或伪报排空。不实现 Case、Serial、Hosted 或 R/N。

联合门要分别核等时 FIFO、取消非首、0/60000、256→257、真实失败码、等待与
脉冲失败后的单次退票、回调交接完成前仍有票、空队退出与下一代无重叠。
这不是新的测试运行记录。
