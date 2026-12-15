# FS 单根授权：静态实现边界

基线 `a2c960036c541a9f8b559ceb6794be6426978425`；其父 `ca9c60c071a70adf64dc4b9afd83e61954326491` 的[编译门测量](verification.md)不覆盖本文件。新模块 `crates/wang-aot/src/fs_root_authority.inc` **未 include、未编译、未执行**。当前生产树缺少下列真实依赖，不能单独编译或凭这个文件开启。这里不改变公开 ABI、对象、任务入场或任何缓存命中行为。

## 只领一张图

`checked_root.rs` 的整图证据仍先于缓存；只考虑其已有范围：普通 Win64 MSVC 自链接、无插件、无裁剪、无全局初始化，私有无参 void main，一个 AfterMs 目标，一次受检的 Task 捕获、PC1 单站 Stop 的观察者，至多一次同目标方法 Cancel。时长不是授权条件。异步体后段不允许再发起工作。不从源码函数名、输出、空 TLS、TID、Task 指针或试验宏授信。

1. 配对的启动代码从受信的链接关系取得**唯一**只读 `FsRootProgramV1`，不是从调用方传来的任意地址做探测。x64 小端，0/8 为本镜像内部同步体和原三参续体 thunk 的重定位，16 起 60 字节 `FsRootSitesV1`，结构共 80 字节（末尾自然对齐，不读填充）。各项 u32：version=1、bytes=60、has_cancel、pc=1、slot=0，再按 `RootPlan::roles` 给出 timer/delay/launch/function/capture/wait/join/target/[cancel/receiver]。有且仅有 8 或 10 个互异 ID；缺席的两个槽归零，合法 ID 0 不表示缺席。C 验证结构和锚的同一性，不能替代编译器对 ID、FnRef、类型和调用边的检查。
2. 初始化真实图门 G 后，调用 `fsra_arm_locked` 绑定启动线程与镜像，不可重复启动或清零重用。实际 `wk_exec_init` 成功后才可签发；初始化或 TLS 读取失败不能解释成根。普通 `emit_main` 必须保留原生 `main(argc, argv)`、插件老路、参数捕获和初始化的顺序。在唯一受证分支调用 `wang_task_run_root_v1(body, resume, sites)`。它用自己的零初始化栈槽执行 `fsra_issue_locked`，在 G 外同步调用内部体；所有退出边先重新取 G、`fsra_revoke_locked`，再排空。即使 TLS 出错也先撤销真实栈借权。持久身份来自单次镜像登记、单调代次、各自的稳定登记 Task、服务代和接收 stamp，不保存栈借权到任务。空闲和故障均不得重新武装。
3. 授权模块不拥有 G，不埋线程、不关句柄、不发回调。所有 `*_locked` 都要求可信调用者持同一 G；不能持队列锁或通道锁跨 G。受检体、释放回调、内存释放及通知排空均在 G 外；物理归还仍由原接收器负责。调用者不能把任意地址、数值“成功”或自己构造的收据传入。登记前的 `can_*` 只读；申请、准备资源后在同一提交临界区重证。登记后校验失败时必须以 `fsra_hold_locked` 保存首因，保留真实未决原件，绝不退回调用者所有权、重放、伪造 Failed 或转走旧入口。

## 真实债与交接点

下表的函数名省略 `fsra_`，均为同一翻译单元内部调用。表中接线尚未完成。授权账只认领和验证，不重复修改图/服务计数。

| 交接 | 唯一调用点与凭据 |
| --- | --- |
| T：计时器 | `can_time_locked` 在启动服务前检查原始调用点。沿 `wk_timer_take_locked` 先做时长/容量/服务检查；登记真实 Task 后，发布拒绝或插队前调用 `record_timer_locked`。服务接纳必须有匹配的实际线程、事件和当前非零 epoch。未接纳走 `wk_timer_publish_locked` 原因 1/2/3，在清掉 rejected 槽前调用 `rejected_timer_locked`，只认真实 Failed、不减未取得的票。根来源核对走 `timer_origin_locked`，禁止从中递归验整队。 |
| F：登记 | `can_observe_locked` 核验目标、入口、计划与唯一实参；`wk_take_join_locked` 返回调用者仍持有时不入账。接管后立即 `record_join_locked`。只有真实服务已接纳、未终态、当前代和双反向索引都成立才是 parked，此时没有观察者线程。目标已终态（包括即时 Failed）直接就绪；若已接管但容量拒绝，保留原释放责任而非伪造已挂起。 |
| 派发 | `wk_exec_submit_locked_v2` 必须在创建前预留真实保管记录。只有 CreateThread 成功、真实 HANDLE 与任务和 stamp 在 G 内绑定后，才由 `dispatched_locked` 把通知责任转给接收记录。OS 拒绝不产生 R；原登记 post 或原服务 claim 负责释放和 Failed。已接受后若校验失败，不能按未接受处理；提交屏障必须阻止未授权用户体并保留双方未决记录。 |
| F：释放 | `wk_dispose_join` 在锁外调用真实 release-only 并回收 F；`wk_terminal_released_join_locked` 复证和完成真实终态后、扣原始帧计数和清除 RELEASED 前，`released_locked` 绑定原始批次、登记类别和稳定回执。无 R 的路径还要求 Failed。不得通过终态布尔值、释放前的 F 或重复读取已消费的栈借权还账。 |
| R 与 N | 接收器真 `wk_turn_take_locked_v1`、`wk_run_with_submit_v2` 与释放后，`returned_locked` 只消费原 custody、活跃栈上的 SPENT 结果、`wk_fs_observe_v2` 真实关柄证明和已排空批次，不读取已消费工作中的 T/F。必须早于回收 custody。没有派发时则由初次拒绝的 `posted_locked` 或服务的 `timed_locked` 核同一个通知批次。不得把 Handle 已关等同于线程已退出。 |
| 取消 | `can_cancel_locked` 比较唯一站点和稳定目标，拒绝越域。合法迟到调用在 `cancel_locked` 返回 UNCHANGED（false），不要求仍 parked，不改已发布结果。活跃目标先预留独立 N，再在 G 下重查，若竞态已结束归还未使用的预留；否则调用真实 `wk_request_owned_locked`。仅 APPLIED 映射 true，不代表通知已完成。锁外 `wk_drain_cancelled` 后，以原 post 在 `wk_fs_end_post_v2` 扣账前调用 `posted_locked`。失败脉冲、未排空或证据有疑义时保管原件；请求不可撤回。 |
| 服务及收尾 | `timed_locked` 在 `wk_timer_retire_locked` 真实释放节点、发布终态并完成通知后，递减 active/pending 及清空 claim 前，复核原代和原 post。服务确实离开 G 后才由现有 `wk_timer_reap_locked` 等待、关柄。`balance_locked` 在借权撤销后区分等待、未决和账平。账平只是本域票据闭合；不证明物理线程退出、根进程成功、业务成功或其他域静默。 |

## 唯一实现的迁入次序（接线前置，不是现成头文件）

下列文件名相对 `crates/wang-aot/src/`。来源为私有 `3272a1f7c7a525b65bcec04145309753afce4440`，只提取真实语义实现。其投影中用过的截行、测试入口、手拼对象、计时上限、第二个业务计时器、审计输出和私有开关均不得移入。不得把新旧两套消费者同时连上同一图。

1. 现有 `runtime.c` 的 Win32 声明、arena/G、Task、Frame、TLS、服务句柄和 registry 一份；`deadline_queue.inc` 和 `deadline_runtime_fs.inc` 的原因/节点/计数定义一份。先拆声明与执行体，不能再编入第二个 reactor。
2. `task_wk1_types.inc`、`task_wk1_api.inc` 中实际使用的接口、`task_wk1_decisions.inc`；`task_exec_fs.inc` 的 G/TLS/内存、实际服务和物理提交前验证。不要引入其旧 worker shell。把 `task_wk1_turn_v1.inc` 的 stamp/turn/receipt、`task_wk1_custody_fs_v2.inc` 的真实保管记录和 `task_wk1_deadline.inc` 的真实服务记录声明前置；不造平行结构或假 ABI。
3. `task_wk1_graph.inc` → `task_wk1_terminal.inc` → `task_wk1_ready.inc`，若需要则取 `task_wk1_channel_ops.inc` 现有取消唤醒边；`task_wk1_turn_v1.inc` 与 `task_wk1_turn_fs_v1.inc` 的唯一 enter/claim/leave/return；`task_wk1_invoke_v1.inc` 的单一调用与排空逻辑，FS 仅传 `wk_exec_submit_locked_v2`。拒绝退到 v1 旧消费端。
4. `task_wk1_custody_fs_v2.inc` → `task_wk1_fs_entry_v2.inc` → `task_wk1_deadline.inc` 的实际实现。通过同 TU 内的真实函数前置声明打断 terminal/submit/timer 与本模块的相互调用；本模块在类型和必要校验器完整后定义。正式根入口使用独立的栈借权而非伪造 receiver，替代演示 `task_wk1_fs_root_v2.inc` 及测试专用 attestation。编译门之外的工作不混入这份授权。
5. **尚未接线的四个边界**：① 编译器 `checked_root.rs`/ `lib.rs` 的角色表、受证体、原 thunk、真实 Panic/失败与取消检查，`emit_main` 只在选中图使用一次根调度，其他入口及其 `drain_workers` 原样。② 上述 FS 调用点和永久未决时的根失败策略、初始 TLS 失败、接收线程退出确认、启动失败及撤权后的清账。③ `native_cache.rs` 绑定新版本和同源对象身份，冷编/暖命中同证；保留旧 `win64-fs-checked-root-compat-v1` 的含义。④ `linker/mod.rs`、`linker/coff.rs`、构建资产选择与打包：现有 `self_link` 无条件选同一 FS 前缀，不能给所有旧镜像添加强制 extern 锚。须证明新配对的只读锚及其重定位仅由受证镜像启动持有，未选旧对象无需新符号，已选缺锚/错版则拒绝，不回退。

## 一组合并验收（未运行）

同源 FS 只构建一次；只用真实编译器和受控进程。核普通 main 参数/返回、暖冷导入与拒错，目标先终态及真实双索引 parked 两种顺序，合法迟到 false、真实 Applied 与失败优先级，受理后未交 OS 的原释放、Failed 与零 R，真实交付后的业务 Panic、退票及独立外域健康对照。按真实事件、代次、双索引和原始回执归因；不能靠延迟猜挂起，也不用外部限时或进程清理代替账平。保留原目标失败调用和未选宽图；不扩大到 Hosted、Case、Serial、自举或其它平台。
