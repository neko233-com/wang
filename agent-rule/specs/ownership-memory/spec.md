# ownership-memory — 所有权、借用与分层内存模型

> 范围：值类型与栈分配、显式 arena/heap 区域、跨模块所有权移交、模块卸载释放、引用计数的过渡定位与体积度量。
> 不含：当前引用计数实现细节（见 [`../gc-memory/spec.md`](../gc-memory/spec.md)）、协程隔离（见 [`../coroutines/spec.md`](../coroutines/spec.md)）、热更全局保留（见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md)）。
> 实现：当前无所有权/借用/arena 源码；运行时现状为 `Rc<RefCell<..>>` 引用计数 + trial-deletion 循环收集器。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-current-state | 现状：引用计数 + 循环回收 | [implemented]（核对自 `value.rs`） |
| R2-layered-model | 分层内存：栈值 / 显式 arena / heap | [planned]（截至 2026-12-06 未实现） |
| R3-ownership-borrow | 所有权、借用与跨模块移交 | [planned] |
| R4-arena-unload | 模块卸载时 arena 整体释放 | [planned] |
| R5-refcount-transitional | 引用计数 + 循环回收为当前实现，长期由本模型取代 | [implemented 现状 / planned 长期] |
| R6-size-metric | 二进制体积可测量指标 | [planned] |

> 目标方向：尽可能无 GC。值类型 + 所有权/借用 + 显式堆/arena 分配；引用计数仅作为过渡实现。本规格禁止宣称已具备 tracing GC 或自动回收全部对象。

---

### R1-current-state — 现状：引用计数 + 循环回收 [implemented]（核对自 `value.rs`）

当前运行时 MUST 如实描述为：容器/对象经 `Rc<RefCell<..>>` 引用计数即时回收无环垃圾；循环引用由线程本地堆登记表 + trial-deletion 收集器处理，`gc.collect()` 可显式触发，每 4096 次分配自动触发一次。

- 依据：`crates/wang-core/src/value.rs`（`Value` 各容器变体、`HEAP`、`collect_cycles`）、`builtins.rs`（`gc.collect`）；与 [`../gc-memory/spec.md`](../gc-memory/spec.md) R2/R3/R5 一致
- 约束 1：文档 MUST 写成“引用计数 + 循环回收”，不得写成 tracing GC、压缩 GC 或“零成本”。
- 约束 2：互持对象、自引用容器在当前运行时由 `gc.collect()` 或自动阈值回收，不再无条件泄漏。

#### 场景
- **Given** 两个 class 实例互相持有的环，**When** 局部作用域退出后调用 `gc.collect()`，**Then** 环被清空回收，不再泄漏至 VM 销毁。

### R2-layered-model — 分层内存：栈值 / 显式 arena / heap [planned]（截至 2026-12-06 未实现）

目标契约：内存 MUST 分三层表达——栈上值类型（整数、浮点、布尔、小结构体按值拷贝）；显式 `arena` 区域（一批对象随区域整体释放）；显式 `heap` 分配（单个对象，按所有权释放）。

- 依据：MainAgent 产品需求（2026-12-06）；当前无源码
- 约束 1：值类型 MUST 在赋值/传参时拷贝，不产生堆句柄；堆分配对象 MUST 携带明确归属区域。
- 约束 2：arena 内对象之间允许互相引用，不需要逐个析构；heap 对象 MUST 有唯一所有权或显式借用关系。
- 约束 3：分层规则与类型系统对齐（见 [`../type-system-generics/spec.md`](../type-system-generics/spec.md)），引用/值类型标注在检查期可判定。

#### 场景（目标，当前不成立）
- **Given** 一个局部小结构体按值声明，**When** 赋值给另一变量，**Then** 拷贝且不分配堆；一批临时对象放入请求 arena，**When** 请求结束，**Then** arena 整体释放，无需逐个引用计数。

### R3-ownership-borrow — 所有权、借用与跨模块移交 [planned]

目标契约：MUST 定义所有权转移与借用规则；跨模块（含 `.wanglib` 装载）移交对象时，归属 MUST 明确，不允许悬挂借用跨越模块版本边界。

- 依据：MainAgent 产品需求（2026-12-06）；当前无借用检查或所有权语法
- 约束 1：借用有效期 MUST 可在检查期判定；越界借用 MUST 报诊断而非运行期 panic。
- 约束 2：跨模块移交规则对齐 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md) R4/R5 的接管与 ABI 校验。
- 约束 3：与协程交互时，跨执行流传递的值必须满足可移交约束（参照 [`../coroutines/spec.md`](../coroutines/spec.md) R2 的可拷贝限制演进）。

#### 场景（目标，当前不成立）
- **Given** 一个 heap 对象从旧模块移交到新模块，**When** 模块接管完成，**Then** 所有权归属新模块；旧模块不再持有可解引用的借用。

### R4-arena-unload — 模块卸载时 arena 整体释放 [planned]

目标契约：模块（含热更卸载、`.wanglib` 替换）持有的 arena MUST 在模块卸载时整体释放；heap 对象按所有权判定是否随模块释放或移交。

- 依据：MainAgent 产品需求（2026-12-06）；当前 loader 为全量重解析 + VM 重装，无模块级 arena（见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R6）；已实现的 `.wanglib` 整包替换靠丢弃旧函数/类型/非热全局 + 引用计数/循环回收释放旧对象，不是 arena 整体释放
- 约束 1：arena 整体释放 MUST 可判定边界，不依赖遍历环引用。
- 约束 2：`hot var` 保留的值不随模块卸载释放（规则见 hot-reload R2/R5），其归属在新模块重载后重定。
- 约束 3：卸载后残留的旧模块对象 MUST 被诊断或处置，不允许悬挂指针进入新模块。

#### 场景（目标，当前不成立）
- **Given** 模块卸载时其 arena 内有一批互相引用的对象，**When** 卸载完成，**Then** arena 整体回收；不需要逐一断开引用环。

### R5-refcount-transitional — 引用计数 + 循环回收是当前实现，长期由本模型取代 [implemented 现状 / planned 长期]

`Rc<RefCell<..>>` + trial-deletion 循环收集器 MUST 定位为当前可用实现；长期目标由所有权/借用 + arena/heap 模型取代，降低引用计数与收集器覆盖范围，不演进为 tracing GC。

- 依据：MainAgent 产品需求（2026-12-06）；现状见 [`../gc-memory/spec.md`](../gc-memory/spec.md) R2/R3/R5/R7
- 约束 1：过渡期间新增运行时值 MUST 评估是否可直接进入所有权模型，避免继续扩大 `Rc` 面。
- 约束 2：规格与文档 MUST NOT 对外宣称“已有 tracing GC”或“自动回收全部对象”；可写“引用计数即时回收 + 循环回收器”。
- 约束 3：循环引用已由 gc-memory R3 的收集器处理，不得再写成“必然泄漏”；收集器不移动、不压缩、不扫描栈的边界必须保留。

#### 场景（目标，当前不成立）
- **Given** 新语言特性需要容器存储，**When** 落地，**Then** 优先采用 arena/值类型路径；引用计数仅用于过渡期兼容桥接。

### R6-size-metric — 二进制体积可测量指标 [planned]

目标契约：MUST 给出可复现的体积度量：`cargo build --release` 后统计 `wang` 二进制体积与 AOT 产物体积，并与同功能 Go 程序对比；体积目标方向为接近 Go。

- 依据：MainAgent 产品需求（2026-12-06）；当前无体积基准脚本
- 约束 1：指标 MUST 写明测量命令、产物路径与统计口径（ stripped / unstripped 分开），禁止写"体积很小"等不可判定描述。
- 约束 2：在基准脚本落地前，具体字节数目标为 [planned]，不得写入 README 作为已达指标。

#### 场景（目标，当前不成立）
- **Given** release 构建完成，**When** 目标基准统计 `target/release/wang` 与某 AOT 可执行文件字节数，**Then** 输出两者体积并附同功能 Go 程序的对照值。
