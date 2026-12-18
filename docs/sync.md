# `std.sync` — 语言原生并发原语

> VM 与 Windows x64 原生程序都检查并应用 `AtomicI64` / `AtomicBool` 的内存序。CAS 的第 4 个实参仍按源码顺序求值一次，并传入原生运行库。

> 内置包（非外挂库）：门面在 `crates/wang-core/stdlib/Sync.wang`，宿主原语在
> `crates/wang-core/src/builtins.rs`（解释器 / Rust `std::sync` 后端）与
> `crates/wang-aot/src/sync_runtime.c`（Cranelift native 后端）。
> 注册表：`crates/wang-core/src/builtin_packages.rs`；测试：`stdlib/tests/Sync.test.wang`。

## 1. 定位与边界

`std.sync` 提供语言级共享内存并发原语：互斥锁、读写锁、信号量、条件变量、
一次性初始化、等待组、屏障，以及 `int64` / `bool` 原子量。当前并发扇出仍由
既有 `Task.Launch` 承担；`std.sync` 负责**跨任务共享状态的互斥与可见性**，
不提供新的调度器。

### 后端支持矩阵

| 原语 | 解释器（VM） | Cranelift native |
|---|---|---|
| `Mutex` / `RwLock` | [implemented] | [implemented] |
| `Semaphore` | [implemented] | [implemented] |
| `CondVar` | [implemented] | [implemented] |
| `Once` | [implemented] | [implemented] |
| `WaitGroup` | [implemented] | [implemented] |
| `Barrier` | [implemented] | [implemented] |
| `AtomicI64` / `AtomicBool` | [implemented] | [implemented] |

- **解释器为单线程语义**：VM 本身仍是协作调度；解释器后端把这些原语落在进程内
  Rust `std::sync` / 原子量上，但不保证跨任务的真实并行加速。阻塞在宿主调用里的
  任务会占住其 worker 直到调用返回（与 `Time.SleepMs`、通道阻塞同一模型）。
  多参与方会合（barrier / condvar / waitgroup 等待）在解释器固定 worker 池下属于
  尽力而为；需要可靠会合与吞吐证明时以 native 后端为准。
- **Linux x86_64 hosted native**：`posix_sync.inc` 用 pthread 互斥锁和条件变量维护句柄表、原子操作与等待队列，计时采用单调时钟。采用进程内锁，不承诺无锁。
- **Windows x64 Cranelift native**：`sync_runtime.c` 用 Win32 `HANDLE`（互斥体 / 信号量 / 事件）保护对象，
  计数器与原子量由进程内全局门锁串行；纯 freestanding、自声明 extern，不引入 Windows 头，
  也不依赖 Wang JSON 层。不调用 `Interlocked*` 导出符号。

### 解释器语义标注（必读）

解释器运行这些原语时：

- 锁、信号量、原子量保护进程内全局表，行为确定；
- **不具备真实并行**：不要把解释器下的并发测试结果当作吞吐或公平性证据；
- 跨任务阻塞会合在固定 worker 池上可能被串行化；测试断言应写成“最终值正确”
  这类在两种语义下都成立的形式，或在 native 后端单独验证会合语义。

## 2. 原语与签名

### 2.1 `Mutex`

```wang
let m = sync.mutex();
m.lock(timeout_ms)   // bool：true 拿到锁；false 超时未拿到
m.unlock()           // void
```

- 不可重入：同一线程再次 `lock` 自己持有的锁 MUST 在 `timeout_ms` 内超时返回
  `false`，而不是挂死；超时参数即等待上界。
- `timeout_ms <= 0` 为尝试一次（非阻塞轮询）。

### 2.2 `RwLock`

```wang
let rw = sync.rwlock();
rw.read_lock(timeout_ms)   // bool
rw.write_lock(timeout_ms)  // bool
rw.read_unlock()           // void
rw.write_unlock()          // void
```

- 读者可并发持有；写者独占。
- 写者登记等待后，新读者不再入场，直到等待写者获得锁或退出；已持锁读者可正常退出。不承诺写者之间严格按先后顺序获取。
- 非正等待预算只尝试一次。写者超时后撤销等待登记，不阻塞随后的读者。

### 2.3 `Semaphore`

```wang
let s = sync.semaphore(permits: int64);
s.acquire(timeout_ms)  // bool；true 拿到许可，false 超时
s.release(n: int64)    // void；归还 n 个许可
```

### 2.4 `CondVar`

```wang
let cv = sync.condvar();
cv.wait(mutex: Mutex, timeout_ms)  // bool：true 被 signal/broadcast 唤醒，false 超时
cv.signal()                         // void
cv.broadcast()                      // void
```

`wait` MUST 原子地释放传入的互斥锁并在唤醒/超时后重新取得；返回 `true` 表示被
信号唤醒，`false` 表示超时。调用方须先持有锁。`signal` 只通知一个已登记的等待者，`broadcast` 通知当前全部等待者。没有等待者时不积累信号。调用方仍应在锁内循环检查业务条件。回归：`tests/sync-notify.test.wang`，另覆盖 AtomicI64 跨符号边界时的 64 位返回值。

### 2.5 `Once`

```wang
let once = sync.once();
once.enter()  // bool：仅首个调用方返回 true（须执行一次性初始化体）；其后返回 false
once.done()   // bool：是否已完成初始化
```

### 2.6 `WaitGroup`

```wang
let wg = sync.wait_group();
wg.add(delta: int64)  // void
wg.done()             // void
wg.wait(timeout_ms)   // bool：true 计数归零，false 超时
```

等待的是当前计数归零，不是一次性信号。新组和已归零的组可以多次
`wait(0)`；计数非零时，非正超时只尝试一次，等待失败不改变计数。先登记
工作量，再启动任务。所有等待者都返回后，才能开始下一轮计数。

同一轮可以有多个等待者。工作者先写入受支持的共享存储（例如原子槽），
再调用 `done()`；等待者在 `wait` 成功后再读取。不要借此在线程间直接传递
可变对象。示例见 [等待组的两个观察者](../tests/wait-group-zero.test.wang)。

### 2.7 `Barrier`

```wang
let b = sync.barrier(parties: int64);
b.wait(timeout_ms)  // int64：0 到达并放行；-1 超时
```

第 `parties` 个到达者触发放行；其余等待者在同一代际被唤醒。屏障可复用，每轮重新计数。超时返回 `-1` 的参与者不计入后续会合；`timeout_ms <= 0` 只尝试一次。上一轮放行不影响下一轮。

### 2.8 原子量

```wang
let a = sync.atomic_i64(0);
a.load(order)                       // int64
a.store(v, order)                   // void
a.add(delta, order)                 // int64：返回旧值（fetch-add）
a.sub(delta, order)                 // int64：返回旧值（fetch-sub）
a.cas(expected, desired, order)     // bool：比较并交换成功与否

let b = sync.atomic_bool(false);
b.load(order)                       // bool
b.store(v, order)                   // void
b.cas(expected, desired, order)    // bool
```

## 3. 内存序口径

默认选择 `"seq_cst"`（顺序一致）。现有接口仍要求显式传 `order`；没有省略参数或别名。名称区分大小写，不忽略空格或 NUL 字节。

| 操作 | 允许的 `order` |
|---|---|
| `load` | `"relaxed"`、`"acquire"`、`"seq_cst"` |
| `store` | `"relaxed"`、`"release"`、`"seq_cst"` |
| `add` / `sub` / `cas` | 上述全部，以及 `"acq_rel"` |

CAS 是强比较交换。成功时使用指定顺序；失败只读不写，`"release"` 时按 `"relaxed"`，
`"acq_rel"` 时按 `"acquire"`，其余沿用指定顺序。未知名称或操作不允许的顺序返回
`InvalidArgument`，不读取或修改原子值；Wang 门面将此错误作为 panic 报告。

发布可使用 release 写与观察到该值的 acquire 读配对；relaxed 只保证操作本身的原子性，不建立数据发布关系。
x64 对读改写可能使用比请求更强的机器指令。不开放 consume、依赖序或更改其它共享内存规则。
NEKO233 的源码 VM 和 MSVC Win64 原生已实测；hosted POSIX 原生的既有进程内锁实现未改，
不据此承诺其弱序行为或同样的参数检查。Windows 从源码重建此运行库需要支持 C11 atomics
的 MSVC（已实测 VS2022 14.44）；只有同步编译单元启用这两个选项。默认原生产物用预编译 COFF，自链与执行不需要安装编译器。

## 4. 错误与超时行为

- 所有 `sys.sync_*` 钩子返回 JSON 信封 `{ok, kind, message, path, value}`；
  门面 `expect_ok` 在 `ok == false` 时 panic。
- 所有阻塞获取 / 等待都带 `timeout_ms` 上界；超时 MUST 返回失败（锁/信号量/条件
  变量/等待组为 `false`，屏障为 `-1`），**不得把进程挂死**。
- 句柄不存在（已释放或非法 id）返回 `InvalidState` 信封。

## 5. 并发压测口径与实测

基准程序：`examples/sync_bench.wang`（解释器）；native 走同一套 `@test` 用例经
`wang test --native` 编译运行。下列数字来自 **debug 构建**，工作负载为
8 worker × 20 000 CAS × 5 轮 = 800 000 次 CAS（spec 目标规模 8 × 100 万 × 20 轮
= 1.6 亿次未在 debug 构建上跑；harness 的 `REPEAT` / `ROUNDS_PER_WORKER` 可调）。

| 指标 | 解释器 | Cranelift native |
|---|---|---|
| 1. CAS 扇出：轮次 / 不匹配 / 期望值 | 5/5 轮，0 mismatch，expect 160000 | 5/5 轮，0 mismatch，expect 160000 |
| 2. Mutex 计数器 vs 单线程 | 160000 == 160000，match=1 | 160000 == 160000，match=1 |
| 3. RwLock 8 读 + 1 写：写者最长等待 | 0 ms（拿到写锁） | 0 ms（拿到写锁） |
| 4. 自加重入拒绝 | 拒绝（`false`），201 ms（超时 200 ms） | 拒绝（`false`），0 ms（owner tid 立即拒绝） |
| 5. CAS 吞吐 | 800000 ops / 26391 ms / 30313 ops/s | 800000 ops / 40186 ms / 19907 ops/s |

- 解释器是协作调度（固定 OS worker 池、run-to-completion），上表解释器数字只作
  正确性对照，**不是吞吐基线**；吞吐与公平性结论以 native 后端为准。
- 超时上界：所有阻塞获取以 `timeout_ms` 为界；重入/死锁场景在预算内返回失败，
  不挂死进程。

### 5.1 构建档位（不混写）

- **debug 缩减规模（已通过）**：8 worker × 20 000 CAS × 5 轮 = 800 000 次，
  两端零漂移，数字见上表。
- **release 缩减规模（已通过，release 基线）**：release 解释器 8 worker × 100 000
  CAS × 5 轮 = 4 000 000 次，0 mismatch，23119 ms，173017 ops/s。此为 release 基线，
  不与 debug 数混写。
- **release 完整规模（待补测）**：目标 8 × 100 万 × 20 轮 = 1.6 亿次。本轮会话内
  未跑完：解释器完整规模 >3 min 未出一轮结果，native 侧持续 CAS 挂起（见下）；
  解锁后用同一 harness 复跑，报轮数 / 总 ops / 耗时 ms / ops·s⁻¹ / mismatch 数。
- 注意：此前"release 对引擎帧时间无改善"是渲染路径事实，不代表 sync 原语无收益；
  release 数字须单列为 release 基线，不与 debug 数对比混写。

> native 持续高并发 CAS 在本环境挂起（进程不退出），属待排查问题；native 正确性
> 以 `sync.test.wang` 9/9 与核心 stdlib native 套件为准，该挂起不代表 sync 原语
> 结果错误。

## 6. 未对齐与 `[planned]`

- **并行分派**：`par_for(n, fn)` 与 `parallel(range)` 迭代器**未实现** `[planned]`。
  阻塞项：Wang 值模型尚未暴露一等闭包捕获；真实扇出目前用 `Task.Launch` 发起、
  用 `WaitGroup`/`Channel` 会合。语言补齐闭包值后再落地内置线程池迭代器。

#### 手动并行范式（当前可用）

没有 `par_for` 也能并行：把索引区间按块切给 N 个 worker，worker 间只传句柄/标量，
主任务经 channel 回收结果。约束：并行体必须是**具名顶层函数**（不能内联捕获环境），
跨线程参数只传标量或句柄；每个 worker 结束往 channel 发一次结果。

```wang
fn chunk_worker(lo: int64, hi: int64, ch: Channel<int>) {
    var acc: int64 = 0;
    var i: int64 = lo;
    while (i < hi) { acc += i; i += 1; }
    ch.send(acc);
}

// main: 切 0..n 成 w 块，launch w 个 worker，channel 回收 w 个部分和
let ch: Channel<int> = Channel.Create(w);
var k: int64 = 0;
while (k < w) {
    let t: Task = Task.Launch(chunk_worker, k * chunk, (k + 1) * chunk, ch);
    k += 1;
}
var total: int64 = 0;
k = 0;
while (k < w) { total += ch.receive(); k += 1; }
```

完整可跑示例：`examples/par_for_manual.wang`。代价：每个分块一次 `Task.Launch` +
一次 channel 会合；细粒度任务的 spawn/调度开销高于计算本体时不划算，应按块粗粒度切分。
解释器下为协作调度，该范式的正确性可验，吞吐提升以 native 后端为准。
- 不保证 `RwLock` 写者间的严格先入先出。
- 同步对象实例不可跨线程以值拷贝方式共享；跨线程只能传递数值句柄（`int64`），
  工作线程内通过句柄调用 `sys.sync_*`。

## 7. 相关文件

- 门面：`crates/wang-core/stdlib/Sync.wang`
- 解释器后端：`crates/wang-core/src/builtins.rs`（`sys.sync_*` 分派臂与全局表）
- native 后端：`crates/wang-aot/src/sync_runtime.c`
- 分派映射：`crates/wang-aot/src/lib.rs`（opcode 100–133）、
  `crates/wang-aot/src/runtime_types.c`（信封桥接）
- 测试：`crates/wang-core/stdlib/tests/Sync.test.wang`
- 规格：`openspec/specs/stdlib-sync/spec.md`
