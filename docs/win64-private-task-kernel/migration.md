# WK1 · 选择、物化和合并门

[内核契约](contract.md) · [执行器接口](design.md)。
本页全部为下一阶段的实施与验收条件，不是已写入的代码、开关或测试结果。
行号固定于 f9ee1da，未加前缀的源码路径相对 `crates/wang-aot/src/`。

## 一次决定，沿编译链传递

1. 只有 target 与 host 完全相同且为 Windows x86_64 MSVC 才选择 WK1。
   当前 `lib.rs:1153–1197,6171`、`logging.rs` 用 var_os 检查存在性，
   `lib.rs:6440` 和 `targets.rs:138` 用 var 检查字符串。未来在统一入口读取一次，
   向工具链报告、能力检查、增量准入、对象生成和链接传同一不可变结果。
   `WANG_AOT_CC` 未设置走 FS；合法字符串已设置（包括空串）走现有 Hosted 诊断路，
   不取其值做新程序路径。非 Unicode 的现有分歧须在物化前显式拒绝，不得落回 FS。
   不改跨编译器、非 Windows、非本机 x64 MSVC、插件加载、附加 host 或 GUI 选择规则。
2. 在 `lib.rs:6231–6238` 附近的缓存查询之前完成原 target/worker/插件、计划和模式证明；
   import 必须按原受检调用实际需要产生。未获支持就明确拒绝，不能靠删 import、
   编译后缺符号、回落普通 Join 或更换链接器绕过。Hosted 仍拒绝 AfterMs、本地 deadline、
   Channel.Select、受检非链接普通叶、私有 packet/case 和 Serial。保留原来能运行的
   普通受检任务和 Join，不把它们改成拒绝。VM 不选 C 执行器。
3. 只允许下面的一次性 TU 选择，不提供用户宏开关、运行时切换、DLL 搜索或探测式回退。
   `WANG_FREESTANDING` 的判断仍按 defined 语义，不把值 0 解释为反向选择。
   **拟用内部字面标记** `WANG_WK1_HOSTED_X64` 仅由 Rust 在选定的 Hosted 本机源头生成；
   未经选择不得由机器上已有的定义开启。双方同时选择、目标不符、无效私有组合报错。
   其他目标保留旧实现，不因 `_WIN32` 或 MSVC 宏单独命中。
4. 在 `runtime.c` 的 FS 原调度区（1630–2760）或选中 Hosted 的调度区（3471–4386）
   **择一**纳入同一 `task_win64.inc`。在这两处之外保留公用位解码器（23–122）、
   两侧 ABI 声明、stdio、时钟、字符串、插件和测试主入口；特别保留 Hosted
   `wang_runtime_error`、`wang_bits_f64`、sleep 的取消检查和 `:4426` 的同步 pending 判定。
   新路径不编译旧 WTask/WResume 图。所有平台声明在使用前到位；不把裸 Win32 extern、
   预处理器别名和 CRT 声明混在同一分支。
5. 同一 TU 内依次放入：已选执行器的标量和平台原语声明 → 共用记录与前向声明 →
   唯一适配器实现 → 通道与图状态 → 终态、调度及截止处理 → 现有 ABI 包装。
   保持私有 include 的先决类型和前向依赖（如 FsCaseBatch → 终态 claim，
   终态声明 → serial 定义，deadline 类型 → case_deadline）。互调先声明，
   禁止复制一份静态图或递归 include。宏不泄漏到追加的 thunks。

| 路径 | 源、对象与符号边界 |
|---|---|
| FS 本机 | 遵守 `scripts/build-aot-runtime.ps1` 的受控源码与相对 include 约定，私有门只写隔离目录。保持 /TC /O2 /Gy /Gw /GS- /Zl /Brepro、freestanding 宏及同源 chkstk.asm。只有原无 CRT 的分配/内存函数和批准的 Win32 导入；不得带 windows.h、CRT TLS/stdio、隐式 CRT 帮助符号。由 `linker::self_link` 继续处理原 FS / Types / sync / log，按需要链接。 |
| Hosted 本机 | `lib.rs:66,6455–6459,6569–6595` 当前只拼 RUNTIME_C 与 thunks。未来须先把活动 WK1 的所有本地 include 按清单从编译期 include_str! 逐层内联，保持宏作用域和声明顺序，再追加 thunk；系统头文件由 MSVC 处理。不得依赖运行时源码树、当前目录、额外 /I 或复制旁置头。保持 /TC、CRT memory/TLS/stdio、独立 runtime_types、Windows sync、Ws2_32.lib 与 GUI mainCRTStartup；不带 FS obj、无 CRT 自定义入口或私有符号。 |
| 其他 | 仍走原条件分支。不得给 POSIX/Cross 装配 WK1、改动日志拼接、挪用插件或自定义 dl 路由。 |

**源闭包不是对象存在性。** 明确每个活动 include 的唯一槽位和依赖，未知本地引用、
重复、循环、漏项、依赖绝对路径或 `__FILE__/__LINE__` 语义的片段阻止接入。
Hosted 的 `runtime_cache.rs:93–114` 只写单个临时 runtime.c；源串必须包含选择结果、
展开正文与 thunk，一同按原 target/flags/source 派生缓存键，再校验对象摘要。
改变任一嵌入源应使活动缓存失效。FS 另记模式、源闭包原始字节摘要、编译参数、生成对象和
CLI .d 对应关系。`build_support/windows_pair.rs` 的六源 Types marker 不证明 FS 新鲜；
禁止旧 FS 补洞或把私有 marker/object 安装为默认。

**私有隔离。** W5 只用同源 FS + WANG_FS_OWNED_PACKET_V1、WANG_FS_CASE_V1、
WANG_FS_CASE_LINKED_V2；事件/探针宏只属于隔离夹具。Serial 只用同源 FS +
WANG_PRIVATE_SERIAL_I32_V1=1，编译器 `WANG_P01_TYPED_ASYNC` 未设置或空为关，
精确 1 为开、其他非空报错；不启用 Case。保持 ABI2/3 冷包隔离。默认、Hosted 均不得由缓存、
环境遗留或共享对象获得这两类私有符号；保持原 FS 本地 I/O 探针边界，不迁入 Hosted。

## 实施分工（拟议文件）

一个集成负责人维护组装点和接口冻结；其余人只交模块，不复制或同时修改 runtime.c。
先冻结内部字段、类型和静态函数声明，以下各行可独立完成，最后一次接线。
多行标到同一源区表示读取不同责任；原地删除旧路径只由接线负责人在合并时执行。

| 独占负责人 | 主要来源及所交模块 | 合并前的直接断言 |
|---|---|---|
| 图与调度 | `task_state_win64.inc`、`task_ready_win64.inc`、既有 `task_terminal_fs.inc`，源 1900–2001、2112–2435、2455–2760 的图语义，对读 3521–3599、3644–3679、3818–3949、4071–4386 | 终态只发布一次，双链只摘一次，立即与迟到 ready 同结果；取消不动目标，重挂沿用一票；无线程父等待子债；清理不持锁。 |
| FS 执行器 | `task_exec_fs.inc`，源 1990–2064、2216–2239、2368–2435、2678–2699 的平台调用 | 交接前后失败分开，TLS 未安装无用户入口；转交、归还、析构不重复；无 CRT。 |
| 池执行器 | `task_exec_pool_win64.inc`，源 3489、3556、3579、3600、3952–4069、4104–4169 的平台调用 | 无消费者不得提交；同一池线程跨两个受控任务保留逻辑 ID、清 TLS；驻留空闲不计 pending。 |
| 通道 | `task_channel_win64.inc`，源 1646–1889、3626–3643、3682–3805 | 合法零值、空、关闭、余量、同通道、左优先与唤醒窗口分开；不跨模式改写错误边。 |
| 截止与私有接点 | `deadline_queue.inc`、`deadline_runtime_fs.inc` 的图语义与服务原语拆分；Case、packet、serial 原有 include 只对接已证权限 | 只领一次、扫描非首取消、服务代不重叠；独立 timer、frame、R/N、V1 双 pin 与 epoch 不混用。 |
| 选择、打包与接线 | 独占 runtime.c、`task_win64.inc`、lib.rs、targets.rs、logging.rs、缓存及构建依赖 | 每种活动 TU 无缺失引用、重复定义或越权导入；普通时钟、测试入口与拒绝路由保持；独立目录可物化。 |

## 一次联合门（待实施，未运行）

- [ ] 同一冻结源码先过上述模块的直接断言和选择/失效/符号检查；失败只定位对应模块。
  额外检查 Status 对零载荷、TLS 失败、正常超时、HRESULT 非零成功、首因与额外清理失败的区分。
- [ ] 复用 `scripts/verify-windows-resumable-tasks.ps1`，一次选 VM、PE、Hosted，
  Fixtures 只选 `workers,two_workers,scope,limit_drain` 四个独立数组元素。检查真实 128
  挂起、两次交接、作用域、256 拒绝与丢弃句柄排空。池空闲可驻留，只有 FS 要求物理 worker 退去。
  增加有限握手验证 Thread.Id 主 1、worker ≥2；确定为同一池线程的证据来自适配器直接断言。
- [ ] 仅 VM/PE 补 `task_after_ms.wang` 与 `channel_select_pair.wang`，Hosted 只验证明确拒绝。
  不以任意中断、悬挂或资源耗竭模拟成功。不借此宣称已决定新的 Closed / token 语义。
- [ ] 分开重建同源 W5 和 V1 私有像各一次。W5 用历史回执列出的 3 个结构断言 + 1 个自链接
  生成，唯一新 PE 的 8 行案例为 6 ok、2 个有意 FAILED，stderr 仅
  `deadline primary\nframe primary\n`，自然 rc1 非 Stop，实证 R/N、后续干净案例与外部 timer。
  V1 用 `typed_async_serial_argument.wang.txt` 原 seed4，VM、独立 ABI3、真实 PE 均输出
  `28\n46\n`，检查三个私有导入与 drain，不带 Case。不重放历史 W2/W3a 或旧可执行。
- [ ] 所有新进程执行前纳入各自有界 Job，记录 exit、双流 EOF、Active=0 和触发原因。
  看门狗清理不充当自然退出，不能按名称处理外部进程。
- [ ] 任一未过，保留独立私有候选和首个差异，整组退回已知源码与匹配对象；
  不混合新旧内核/适配器，不覆盖公开资产。通过也不自动开启 Hosted 新能力、改变默认或发布。
