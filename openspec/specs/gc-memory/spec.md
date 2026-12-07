# gc-memory — 引用计数、循环回收与对象存活

> 范围：运行时值的共享模型、回收机制、循环引用处理、热更时的对象存活与可测量性能约束。
> 不含：值类型枚举本身（见 [`../interpreter/spec.md`](../interpreter/spec.md) R2）、协程隔离（见 [`../coroutines/spec.md`](../coroutines/spec.md) R3）、热更全局保留规则（见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md)）、所有权/arena 长期模型（见 [`../ownership-memory/spec.md`](../ownership-memory/spec.md)）。
> 实现：`crates/wang-core/src/value.rs`、`crates/wang-core/src/builtins.rs`、`crates/wang-core/src/interp.rs`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-value-sharing | 值共享与拷贝语义 | [implemented] |
| R2-refcount | 引用计数即时回收 | [implemented] |
| R3-cycle-collect | 循环引用 trial-deletion 回收 | [implemented] |
| R4-hot-lifetime | 热更与全局持有下的对象存活 | [implemented] |
| R5-collector-api | `gc.collect` 与自动阈值触发 | [implemented] |
| R6-benchmark | 性能可测量指标与基准工具 | [partial]（仅有功能回归，无 CI 基准） |
| R7-ownership-roadmap | 所有权/arena 长期收敛 | [planned] |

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

### R2-refcount — 引用计数即时回收 [implemented]

无环垃圾 MUST 依赖 Rust `Rc` 引用计数即时回收：内部容器在最后一个 `Rc` 强引用释放时析构；`RefCell` 仅作运行期借用检查，不参与回收。

- 依据：`value.rs` 全部容器变体为 `Rc<RefCell<..>>`；`Value::list/map/set/queue/obj/array` 在构造时向线程本地 `HEAP` 登记 `Weak` 槽位
- 约束 1：栈上作用域退出、全局表替换、容器元素移除时，对应 `Rc` 强计数递减；计数归零即立即回收，不等待 GC。
- 约束 2：`RefCell` 借用冲突在运行期 panic，与回收无关；`Rc` 不跨线程共享，VM 内单线程；`go` 协程各自独立 VM（见 coroutines R3）。
- 约束 3：`Json` 变体当前不登记 GC 槽位；json 内部由 serde 树持有，不参与 Wang 容器环。

#### 场景
- **Given** 函数内构造一个未逃逸到全局/容器的列表，**When** 函数返回，**Then** 该列表 `Rc` 计数归零并随作用域退出回收。
- **Given** 值存入全局表，**When** 进程运行期间，**Then** 该值受全局表引用保持存活。

### R3-cycle-collect — 循环引用 trial-deletion 回收 [implemented]

互相引用的对象/容器 MUST 可被同步 trial-deletion 循环收集器回收，不得无条件泄漏至 VM 销毁。

算法（`value.rs::collect_cycles`）：

1. 清理 `HEAP` 中强计数已归零的弱槽位，升级存活槽位为 `Live` 快照。每个快照自身持有 1 个 `Rc` 强引用。
2. 以 `Rc::as_ptr` 为身份建立 `ptr -> index` 表；遍历每个槽位的直接子值，统计内部边 `internal[i]` 与出边表。
3. 判定根：`external_strong = strong_count - 1（收集器快照）`；若 `external_strong > internal[i]`，说明存在收集器快照与内部边之外的强引用（栈、全局表、参数、临时值），标记为可达。
4. 从根出发沿出边标记全部可达槽位。
5. 对未标记槽位执行 `clear()`：清空容器元素或对象字段，断开环；函数返回后快照释放，环内 `Rc` 归零并析构。

- 依据：`value.rs::collect_cycles`、`Live::external_strong`、`Live::edges`、`Live::clear`；`GcStats`
- 约束 1：收集器 MUST NOT 在持有容器可写借用时遍历；`edges` / `clear` 使用 `try_borrow` / `try_borrow_mut`，借用冲突时保守跳过该槽位，不 panic。
- 约束 2：算法为 O(live heap)，不做栈扫描、不移动对象、不压缩堆、无全局 STW 标记阶段；未标记环通过清空容器断开，而非立即释放 `Rc`。
- 约束 3：收集器只处理已登记槽位（`Array/List/Map/Set/Queue/Obj`）；`Json` 与字符串不参与循环判定。
- 约束 4：收集计数 `collected` 按被清空的堆槽位计；一个 `Node` 与它内部的 `List` 各计 1，因此单对象自环常见结果为 2。

#### 场景
- **Given** 两个列表 `a`、`b` 互 push 对方，局部变量离开作用域，**When** 调用 `gc.collect()`，**Then** `collected >= 2`，两槽位被清空。
- **Given** `let keep = list.new(); keep.push(7);` 仍被局部变量持有，**When** 调用 `gc.collect()`，**Then** `collected == 0`，`keep` 内容不变。
- **Given** `class Node { children: List<Node> }`，`a.children.push(a)` 形成自环，**When** 作用域退出后调用 `gc.collect()`，**Then** 回收 Node 与内部 List 两个槽位。

### R4-hot-lifetime — 热更与全局持有下的对象存活 [implemented]

`hot var` 全局在进程内重载时 MUST 保留其值引用；非热全局在 `load` 替换全局表后按引用计数释放。被热全局持有的对象 MUST 存活到下一次重载或进程退出，且 MUST 被循环收集器视为外部根，不得误收。

- 依据：`interp.rs::load`（`preserve_hot` 分支拷贝 `global.hot` 的旧值；新全局表替换旧表）；`value.rs` 根判定基于强引用计数，热全局表持有强引用
- 约束 1：热全局保留的值若构成环，环由热全局作为根保持可达；`gc.collect()` 不得回收。只有成功换成新版本、或显式卸载后旧环才失去根，下一次收集可回收。
- 约束 2：重载时类型不匹配的热全局 MUST 拒绝整包装载并保持旧模块继续服务（不半切换、不回退默认值），旧值仍由热全局表强引用；迁移与回滚规则见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R2/R5。（2026-12-07 起不再使用 `value_type_matches` 回退默认值的口径。）
- 约束 3：`.wanglib` 整包替换时旧模块函数表、类型表、非热全局被丢弃；旧模块对象若只被旧全局/旧栈帧持有，替换后失去根，由引用计数与循环收集器回收。旧模块独有函数不再可调用（见 hot-reload 规格）。

#### 场景
- **Given** `hot var cache: Map<string, i32> = map.new();` 内写入条目，**When** `run -w` 触发一次重载，**Then** `cache` 及其条目存活。
- **Given** 热全局持有的对象形成环，**When** 热全局仍存在时调用 `gc.collect()`，**Then** 环不被回收；**When** 热全局被移除后再次收集，**Then** 环可回收。

### R5-collector-api — `gc.collect` 与自动阈值触发 [implemented]

- `gc.collect() -> i64` MUST 同步执行一次完整 trial-deletion 收集，返回被清空的堆槽位数。
- 运行时 MUST 在累计 4096 次容器/对象构造后自动执行一次收集，避免循环垃圾只在显式调用时累积。
- 自动收集 MUST 在构造器返回前完成，且不得回收正在构造、仍被局部强引用持有的对象（根判定基于强引用计数）。
- 收集器 MUST 可重入安全：收集过程不分配新的被登记容器，不递归触发 `track`。

- 依据：`value.rs::track`（`ALLOCATED` / `GC_THRESHOLD = 4096`）、`builtins.rs` `"gc.collect"`、`checker.rs` 签名
- 约束 1：`gc.collect` 在 native 与 wasm 运行时均可用；不依赖网络/线程。
- 约束 2：自动阈值是固定常量，当前不暴露调参 API；后续可加 `gc.threshold`，但不得在未实现前写入文档。
- 约束 3：收集耗时不保证硬实时上限；游戏关键帧应避免在帧内制造大量循环垃圾，必要时把显式 `gc.collect()` 放在加载/切场景安全点。

#### 场景
- **Given** 连续创建 4096 个双列表环并丢弃，**When** 分配达到阈值，**Then** 自动收集清扫此前环；随后显式 `gc.collect()` 最多只回收最后一个尚未被阈值覆盖的环（测试断言 `collected <= 2`）。
- **Given** `gc.collect()` 无参数调用，**When** 堆为空，**Then** 返回 0，不报错。

### R6-benchmark — 性能可测量指标与基准工具 [partial]

已具备功能级回归：`crates/wang-core/tests/language.rs` 覆盖环回收、可达对象保留、自动阈值触发；`examples/gc.wang` 提供可复现的 CLI 输出。

尚未具备：CI 基准、峰值堆内存统计 API、10 万次分配耗时基线。以下为待落地契约：

- 基准 SHALL 给出测量命令、样本次数与统计口径（中位数或均值），禁止写“性能优秀”等不可判定描述。
- 基准 SHALL 至少覆盖：无环分配/释放、双对象环、长链表、宽 Map、热更后旧对象释放。
- 在基准落地前，README 不得把 GC 写成“零成本”或“硬实时无停顿”。

#### 场景（目标，当前不成立）
- **Given** 基准程序循环 100000 次创建并丢弃双对象环，**When** 基准工具运行，**Then** 输出峰值堆内存（字节）、总耗时（ms）、收集次数与回收槽位数。

### R7-ownership-roadmap — 所有权/arena 长期收敛 [planned]

`Rc<RefCell<..>>` + 循环收集器 MUST 定位为当前可用实现，不是终点。长期由 [`../ownership-memory/spec.md`](../ownership-memory/spec.md) 的值类型、所有权/借用 + arena/heap 模型降低引用计数与收集器覆盖范围。

- 依据：MainAgent 产品需求（2026-12-06）；当前实现见 R2/R3
- 约束 1：新增值类型 MUST 评估直接进入所有权/arena 路径，避免继续扩大引用计数覆盖面。
- 约束 2：本路线 MUST NOT 演进为全堆 tracing GC；目标是让大多数游戏热路径对象无需 GC。
- 约束 3：对外文档 MUST 区分“已实现：引用计数 + 循环回收”与“规划：所有权/arena”，不得把后者写成已可用。

#### 场景（目标，当前不成立）
- **Given** 后续迭代引入新容器类型，**When** 落地评审，**Then** 优先归属 ownership-memory 的 arena/值类型方案；引用计数桥接仅限过渡期兼容。
