# 实验性非阻塞 Task Join

`Task.LaunchResumable(worker, args...)` 显式启动一个可休眠的 Wang 任务。具名、非泛型、无 `take`/`var` 参数的 `async fn` 返回 `void`，首句绑定受检的 `await task.Join()`、`await task.Await()` 或 `await Task.Join(task)`。最多支持八个受检挂起位置，每组条件分支的两个潜在位置都计入上限。每个目标必须是已验证的 Task 参数，多个挂起点可以引用同一个参数或句柄。原有单点形式仍支持。

~~~wang
fn prepare(ready: Channel<int>) {
    ready.Send(1);
}
async fn after(task: Task, value: int) {
    let completed = await task.Join();
    if completed {
        Io.Println(value);
    }
}
fn main() {
    let ready: Channel<int> = Channel.Create(1);
    let upstream = Task.Launch(prepare, ready);
    let followUp = Task.LaunchResumable(after, upstream, 42);
    ready.Receive();
    Assert(followUp.Join());
}
~~~

- **运行语义。** 等待中的续体不占 worker、不进 ready 队列。目标终态尚未发布时注册；已完成目标则立即安排恢复。结果为成功 `true`，取消或失败 `false`。同一受检的 await 指令恢复时直接读取该 `bool`，不重新执行 Join。只有 ready 的工作由 VM/显式 Windows 宿主池调度，默认 Windows x64 PE 在 ready 时才创建线程。
- **作用域、取消与失败。** 从有句柄任务内启动，和 `Task.LaunchScoped` 一样挂接父作用域；顶层/无句柄的 `wang func` 启动仍形成根。父任务在所有后代清理完成并发布终态以后才结束。父任务直接取消或继承的绑定令牌被取消时，休眠后代不等被等待目标就能撤销；目标不会被顺带取消，已就绪任务在递交检查点撤销，已经发生的副作用不撤回。子任务失败按现有规则向上汇总为失败，不取消兄弟。等待目标失败只注入 `false`；若目标是自己或祖先，也立即注入 `false`，不注册等待。
- **固定捕获。** 最多四个固定槽。可捕获整数、浮点、布尔、经同一调度器认证的 Task、整数 Channel 和整数 Arc；只用局部变量或标量字面量，先读完槽再 retain Arc。禁止计算型实参、类/借用/转移、令牌、容器和动态回调。续体及可达的直接调用不读取全局量，只允许以同一个受检原语创建挂接的子续体，不能调用其他会等待的任务/通道操作或脱离作用域启动；通道只使用 `TrySend`。其他未证明路径在 `wang check` 拒绝。
- **顺序挂起点。** await 之间只准直线表达式和推断类型的不可变局部量。前序 Bool、标量及从已捕获 Arc 克隆得到的整数 Arc 共用十二个固定保存槽。每个恢复位置验证 PC 和已初始化掩码，只执行当前阶段，不重做之前的副作用；阶段之间复用同一个帧。直接取消可阻止再注册、移除休眠阶段或阻止已就绪结果递交。当前任务发生已检查故障时不再执行后置操作数。
- **条件挂起点。** 支持多个顺序的顶层 `if/else`，共用一张无环续体图：每组的两个分支都以受检的捕获 Task await 开始，后面只能有推断类型的不可变绑定和受检表达式；分支后下一句必须是共同的顶层 await。每个条件只求值一次，只注册所选的 Task，分支局部量在自己的汇合前释放。每个汇合的外层 spill 掩码必须在两条路径上一致。嵌套分支最多两层词法路径，各自在同一作用域立即汇合。分支中的标量可跨内部挂起，离开所属区域即清除；分支内 Arc 可以在同一步使用并释放，不能跨内部挂起。缺少 else、第三层或循环挂起、非汇合处的附加 await、分支内提前返回、非立即汇合都由普通检查拒绝；不改普通 async。
- **资源边界。** 每个调度器/原生进程最多 256 个在途固定帧；所有阶段共用一个容量及排空票据。超限返回已失败的、没有运行副作用的 Task。首次分配失败不能返回有效句柄，直接报告运行错误；Win64 线程/队列 admission 失败会清理已交接捕获后发布失败。任务句柄登记仍保留到进程结束；这不是 Task/Channel 句柄回收、零分配池，或任意等待环检测。
- **目标。** 多线程 VM 与 Windows x64 MSVC Cranelift（默认独立 PE 及显式宿主）。WebAssembly、其他原生目标和热更新实验入口显式拒绝，不回退到阻塞。普通 `await`、调用 async 函数及其他 Task 启动方式均不变。任意悬挂点、通用跨点活局部值、任意作用域组合与单线程异步调度仍为计划。

## 验收

- `cargo test -p wang-core --lib scheduler::resume_tests`：VM 只允许一个实际 worker。三个独立 PC 均验证休眠、入队未运行和已递交后的直接取消；每次休眠期间单 worker 能执行独立就绪工作，且同一帧只有一张排空票据。

- `cargo test -p wang-cli --test resumable_task_parity`：普通检查拒绝、运行时拒绝、成功与失败、挂起链、固定槽 ABI、容量拒绝与退出排空。
- `pwsh -NoProfile -File scripts/verify-windows-resumable-tasks.ps1 -Wang target/debug/wang.exe`：VM、默认 PE 与显式宿主三条真实路径，精确输出和退出状态；通道门控 100 次竞争/轮。等待的目标由通道阻塞，额外的文件标记只让外部测试在固定阶段采样真实 OS 线程 ID。注册 128 个仍休眠的帧前后，线程清单必须完全相同，不能用运行时配置并行度冒充实测。三个独立目标分别门控，验证独立 PE 在每次重新休眠前归还前一阶段的 OS worker；宿主池允许运行后空闲线程继续存在，所以总线程数不是占用证明。还覆盖第八个 PC、第十二个槽、两种越界拒绝和同一 Task 重复使用。结构化夹具验证父等待子、父及绑定令牌取消、嵌套故障与兄弟不受影响、祖先 Join 返回 false。条件夹具固定左右两条分支及共同汇合的输出和故障，分别实测选中分支与独立汇合目标休眠时的线程数，并与父作用域取消竞争。Win64 还验证两组依次选择相反目标、八个静态位置、第二条件故障和第二分支继承取消，不重复执行前一条件；嵌套夹具验证标量遮蔽与恢复、挂起不占 PE worker、故障时清理 Arc，以及内层休眠的父取消。计数夹具另验证真实同 PC 回边、故障及取消停在当轮、两个等待目标门控。新增图形以 VM/Win64 证据为准，Linux 此轮未复验。
- Windows 门禁每次使用新输出根目录。显式 Hosted 用例只在本轮共用经收据校验的 C 运行时目标文件；运行时内容（含生成的 C 胶水）不同时使用不同缓存键并按需重编。每个用例仍独立链接，并只从原来的用例目录执行本轮新建的 PE。默认 PE 和 VM 路径不变。
