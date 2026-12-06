# gc-memory — 引用计数、循环回收与对象存活

> 范围：运行时值的共享模型、回收机制、循环引用泄漏、热更时的对象存活与可测量性能约束。
> 不含：值类型枚举本身（见 [`../interpreter/spec.md`](../interpreter/spec.md) R2）、协程隔离（见 [`../coroutines/spec.md`](../coroutines/spec.md) R3）、热更全局保留规则（见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md)）、所有权/arena 长期模型（见 [`../ownership-memory/spec.md`](../ownership-memory/spec.md)）。
> 实现：`crates/wang-core/src/value.rs`、`crates/wang-core/src/interp.rs`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-value-sharing | 值共享与拷贝语义 | [implemented] |
| R2-refcount | 当前引用计数回收机制 | [implemented] |
| R3-cycle-leak | 循环引用必然泄漏 | [partial]（已知缺陷） |
| R4-hot-lifetime | 热更与全局持有下的对象存活 | [partial] |
| R5-collector-options | 循环回收方案取舍 | [planned] |
| R6-benchmark | 性能可测量指标与基准工具 | [planned] |
| R7-refcount-transitional | 引用计数为过渡方案，长期由所有权模型取代 | [planned] |

---

### R1-value-sharing — 值共享与拷贝语义 [implemented]

MUST 按 `value.rs` 的枚举表示实现赋值与传参：`Str` 为 `Rc<str>`（不可变字符串共享）；`Json/Array/List/Map/Set/Queue/Obj` 为 `Rc<RefCell<内部容器>>`（可变容器共享内部对象）；整数、浮点、布尔、`Void` 为值拷贝。

- 依据：`value.rs::Value` 各变体、`Value::str` 构造器
- 约束 1：容器赋值与传参 MUST 共享同一 `RefCell`：对别名一侧 `push/set/put`，另一侧通过同一引用可见；当前不存在深拷贝内置操作。
- 约束 2：字符串不可变，别名共享不产生写冲突；可变容器的别名共享在并发协程中不提供互斥保护（协程 VM 隔离，见 coroutines R3）。
- 约束 3：`Obj`（class 实例）字段存于 `Rc<RefCell<Obj>>` 的 `fields: Vec<(String, Value)>`，实例别名共享同一字段表。

#### 场景
- **Given** `let a = list.new(); a.push(1); let b = a; b.push(2);`，**When** 读取 `a.len()`，**Then** 为 2（`a` 与 `b` 共享同一列表）。
- **Given** 两个字符串 `let x = "abc"; let y = x;`，**When** 修改场景出现，**Then** 字符串不可变，不存在写穿别名的路径。

### R2-refcount — 当前引用计数回收机制 [implemented]

回收 MUST 依赖 Rust `Rc` 引用计数：内部容器在最后一个 `Rc` 引用释放时析构；`RefCell` 仅作运行期借用检查，不参与回收。

- 依据：`value.rs`（全部容器变体为 `Rc<RefCell<..>>`）；全运行时未出现 `std::rc::Weak` 或标记清扫分支（已逐文件核对）
- 约束 1：栈上作用域退出、全局表替换、容器元素移除时，对应 `Rc` 计数递减；计数归零即立即回收。
- 约束 2：`RefCell` 借用冲突在运行期 panic，与回收无关；规格不承诺跨线程 `Rc` 可用（VM 内单线程）。

#### 场景
- **Given** 函数内构造一个未逃逸到全局/容器的列表，**When** 函数返回，**Then** 该列表 `Rc` 计数归零并随作用域退出回收。
- **Given** 值存入全局表，**When** 进程运行期间，**Then** 该值受全局表引用保持存活。

### R3-cycle-leak — 循环引用必然泄漏 [partial]（已知缺陷）

当前 MUST NOT 检测或回收循环引用：两个及以上对象/容器经字段或元素互相引用形成环时，环内 `Rc` 计数互相持有，离开作用域后计数不归零，对象必然泄漏直至 VM 销毁。

- 依据：`value.rs` 无弱引用、无环遍历；`interp.rs` 无 GC 根扫描分支
- 约束 1：类实例互持、列表/Map 自引用、json 环（由 Wang 容器间接构造）均在已知泄漏范围内。
- 约束 2：结构相等比较对环有深度上限（`values_equal` 深度 > 32 返回 `false`），防止比较栈溢出，但不回收环。
- 约束 3（残缺）：规格层不提供手动断开环的强制手段；用户 MUST 在释放前主动解引用字段。

#### 场景
- **Given** 两个 class：`class A { other: Obj, }`、`class B { other: Obj, }`，构造 `a.other = b; b.other = a;`，**When** 局部变量 `a`/`b` 离开作用域，**Then** 当前不会回收 `a` 与 `b`（循环引用泄漏；修复回收后本场景 SHOULD 在 VM 结束前被回收）。
- **Given** 列表 `let xs = list.new(); xs.push(xs);`，**When** 作用域退出，**Then** 自引用环泄漏。

### R4-hot-lifetime — 热更与全局持有下的对象存活 [partial]

`hot var` 全局在进程内重载时 MUST 保留其值引用；非热全局在 `load` 替换全局表后按引用计数释放。被热全局持有的对象 MUST 存活到下一次重载或进程退出。

- 依据：`interp.rs::load`（`preserve_hot` 分支拷贝 `global.hot` 的旧值；新全局表替换旧表）
- 约束 1：热全局保留的值若构成环，泄漏随热更持续累积（环不被扫描）；热更多次后环对象数量只增不减。
- 约束 2：重载时类型不匹配的热全局回退默认值（`value_type_matches` 校验），旧值按引用计数释放。
- 约束 3（残缺）：模块卸载后是否有孤儿对象残留，当前 loader 为全量重解析 + VM 重装，无按模块级对象释放保证（见 hot-reload 规格）。

#### 场景
- **Given** `hot var cache: Map<string, i32> = map.new();` 内写入条目，**When** `run -w` 触发一次重载，**Then** `cache` 及其条目存活；被替换的非热局部对象释放。
- **Given** 热全局持有的对象形成环，**When** 多次重载，**Then** 当前环对象不回收，内存占用不下降（已知缺陷）。

### R5-collector-options — 循环回收方案取舍 [planned]

目标契约 SHALL 在以下方案中选定一种落地，并在 changes 文档记录取舍：弱引用打破环、标记-清扫（从栈/全局/寄存器根扫描）、trial deletion（分代试删）。

- 依据：当前为纯 `Rc`，无回收基础设施；方案对比尚未定稿
- 约束 1：回收 MUST 与 `RefCell` 借用规则兼容，回收遍历期间不得持有可写借用。
- 约束 2：协程 VM 隔离（coroutines R3）要求 GC 根集合覆盖每个协程 VM 的栈与全局表。
- 约束 3：热全局属持久根，回收器 MUST 视其为根引用，不得误收保留值。

#### 场景（目标，当前不成立）
- **Given** R3 的 A/B 互持场景，**When** 目标回收器运行一次收集，**Then** 环内无外部引用的 A、B 被回收（当前无此机制）。

### R6-benchmark — 性能可测量指标与基准工具 [planned]

目标契约 SHALL 提供可复现的内存与耗时基准：例如单次运行 10 万次 `list.push`，记录峰值堆内存与总耗时，并在 CI 中对比基线。

- 依据：当前仓库无 benchmark crate、无内存统计 API；`time.now_ms` 仅提供毫秒级墙钟时间
- 约束 1：指标 MUST 给出测量命令、样本次数与统计口径（中位数或均值），禁止写"性能优秀"等不可判定描述。
- 约束 2：在基准工具落地前，本节所有数字目标均为 [planned]，不得写入 README 作为已达指标。

#### 场景（目标，当前不成立）
- **Given** 基准程序循环 100000 次向列表 `push` 整数，**When** 目标基准工具运行，**Then** 输出峰值内存（字节）与耗时（ms）两项可比较指标。

### R7-refcount-transitional — 引用计数为过渡方案，长期由所有权模型取代 [planned]

当前 `Rc<RefCell<..>>` 引用计数 MUST 定位为过渡实现，长期由 [`../ownership-memory/spec.md`](../ownership-memory/spec.md) 的所有权/借用 + arena/heap 模型取代；本路线 MUST NOT 演进为 tracing GC，也不得对外宣称已具备自动回收全部对象的能力。

- 依据：MainAgent 产品需求（2026-12-06）；现状源码为纯 `Rc`（见 R2），无弱引用与根扫描
- 约束 1：过渡期新增值类型 MUST 评估直接进入所有权/arena 路径，避免继续扩大引用计数覆盖面。
- 约束 2：R5 登记的循环回收方案（弱引用 / 标记清扫 / trial deletion）仅作为过渡补丁评估；长期目标以所有权规则消除环，而非补齐 GC。
- 约束 3：对外文档 MUST 保持口径一致：当前是引用计数、循环引用泄漏（R3），不是 tracing GC。

#### 场景（目标，当前不成立）
- **Given** 后续迭代引入新容器类型，**When** 落地评审，**Then** 优先归属 ownership-memory 的 arena/值类型方案；引用计数桥接仅限过渡期兼容。
