# engine-runtime — 引擎对象模型、系统调度与复制钩子

> 范围：游戏引擎侧的组件注册表、系统分阶段调度、网络复制属性、序列化钩子与世界/场景生命周期。
> 不含：注解语法与 `reflect.*` 读取能力本身（见 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md) R1–R6）、协程与线程模型（见 [`../coroutines/spec.md`](../coroutines/spec.md)）、JSON/YAML 值模型（见 [`../stdlib-serialization/spec.md`](../stdlib-serialization/spec.md)）。
> 实现：规划层；当前运行时仅有 class 实例（`Value::Obj`）与静态反射元数据，无引擎注册表。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-component-registry | `@component` 实体组件注册 | [planned] |
| R2-system-scheduling | `@system(phase, order)` 分阶段调度 | [planned] |
| R3-replication | `@replicated(rate)` 复制属性 | [planned] |
| R4-serde-hooks | 组件序列化/反序列化钩子 | [planned] |
| R5-world-lifecycle | 世界/场景生命周期与实体管理 | [planned] |
| R6-reflection-only | 不得依赖反射之外的魔法 | [planned] |

> 本 capability 全部为目标契约；落地前 MUST NOT 在文档或 README 中写成已支持。所有注解参数经 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md) R8 约定的 `reflect.*` 读取。

---

### R1-component-registry — `@component` 实体组件注册 [planned]

目标契约：标注 `@component` 的 class SHALL 被引擎识别为组件类型；引擎维护实体 ID 到组件实例集合的注册表，提供按类型查询、挂载与卸载组件的运行时入口。

- 依据：当前 `Value::Obj` 仅持有字段表与类名；`Reflection.types` 已保留 `@component` 注解（annotations-reflection R4），但无运行期注册表
- 约束 1：组件身份与字段读取 MUST 基于 `reflect.fields` / `reflect.field_type` / `reflect.field_get`，不得假定编译器生成专门的实体表示。
- 约束 2：组件实例生命周期与 [`../gc-memory/spec.md`](../gc-memory/spec.md) R4 的根集规则对齐：注册表视为 GC 根。
- 约束 3：`@component` 参数（如 `order`、`priority`）的键名与默认值规则尚未定稿。

#### 场景（目标）
- **Given** `@component(order = 10) class Enemy { hp: i32, }`，**When** 引擎启动扫描反射元数据并注册组件类型，**Then** 可按 `Enemy` 查询到组件定义；运行时可创建实体并挂载该组件实例。

### R2-system-scheduling — `@system(phase, order)` 分阶段调度 [planned]

目标契约：标注 `@system(phase = "update", order = 1)` 的函数 SHALL 按阶段（如 `init` / `update` / `late_update` / `render`）分桶，桶内按 `order` 升序每帧调用；无 `order` 时取默认值。

- 依据：annotations-reflection R3 的命名参数回退规则；当前解释器只支持按需调用函数，无帧循环调度器
- 约束 1：阶段名与排序参数 MUST 通过 `reflect.get("fn", "system", "phase")` / `reflect.get(..., "order")` 读取；参数缺失的回退规则在落地 changes 中定义。
- 约束 2：系统函数当前 MUST 为自由函数（与 [`../coroutines/spec.md`](../coroutines/spec.md) R2 的启动目标限制一致）；方法形式的系统支持属于后续扩展。
- 约束 3：系统执行顺序 MUST 可判定：同阶段同 order 的顺序由注册顺序决定，不依赖 HashMap 遍历次序。

#### 场景（目标）
- **Given** `@system(phase = "update", order = 1) fn move() { }` 与 `@system(phase = "update", order = 2) fn collide() { }`，**When** 目标调度器跑一帧 update 阶段，**Then** `move` 先于 `collide` 执行。

### R3-replication — `@replicated(rate)` 复制属性 [planned]

目标契约：标注 `@replicated(rate = 20)` 的字段或组件 SHALL 被标记为网络复制属性；`rate` 为每秒同步次数，引擎按节流频率收集变化并下发。

- 依据：字段级注解已可经 `reflect.field_annotations` / `reflect.field_get` 读取（annotations-reflection R6）；当前无网络同步通道
- 约束 1：复制元数据只读自反射；字段不存在于组件定义时 MUST 被诊断而非静默忽略。
- 约束 2：复制值 MUST 走 [`../stdlib-serialization/spec.md`](../stdlib-serialization/spec.md) 的 json 值模型；不可序列化类型（Map/Set/Queue 原生容器）的复制规则待定。
- 约束 3：当前无客户端/服务端身份划分，`rate` 取值校验（0、负、非整数）规则未定义。

#### 场景（目标）
- **Given** 组件字段 `@replicated(rate = 20) pos: f64,`，**When** 目标复制层扫描字段注解，**Then** 读取到 `rate = "20"` 并按 20 次/秒节流同步该字段。

### R4-serde-hooks — 组件序列化/反序列化钩子 [planned]

目标契约：组件 SHALL 能序列化为 json 值（字段快照）并从 json 值恢复；钩子命名、默认字段映射策略与自定义覆写方式在 changes 中定稿。

- 依据：当前只有 `json.*` 自由函数与方法，无对象↔json 的双向映射内置；class 字段经反射可读
- 约束 1：序列化 MUST 保留字段名与类型可判定信息；反序列化失败 MUST 产生诊断而非部分填充。
- 约束 2：循环引用组件（[`../gc-memory/spec.md`](../gc-memory/spec.md) R3）的序列化行为未定义，落地时 MUST 明确拒绝或展开策略。

#### 场景（目标）
- **Given** 已挂载的 `Enemy` 组件实例，**When** 目标序列化钩子导出 json，**Then** json 对象含 `hp` 等字段；从该 json 恢复出的新实例字段值一致。

### R5-world-lifecycle — 世界/场景生命周期与实体管理 [planned]

目标契约：引擎 SHALL 提供世界（World）与场景（Scene）概念：世界初始化、场景进入/退出、实体生成与销毁；生命周期回调通过注解函数登记。

- 依据：当前 VM 入口为 `fn main`（[`../language-core/spec.md`](../language-core/spec.md) R13），无场景栈与实体表
- 约束 1：生命周期回调的注解名（如 `@on_enter` / `@on_exit`）与参数约定未在本规格定稿。
- 约束 2：场景退出时其持有的实体与组件 MUST 从注册表移除，注册表之外的引用释放规则对齐 GC 根集。

#### 场景（目标）
- **Given** 目标世界加载场景 `level1`，**When** 场景进入，**Then** 注册的 `@on_enter` 回调按序执行；退出时 `@on_exit` 回调执行，场景实体全部注销。

### R6-reflection-only — 不得依赖反射之外的魔法 [planned]

引擎运行时 MUST 仅以已实现的 `reflect.*` API 与注解元数据为输入来源；不得假定编译器为引擎生成特殊代码、字节码分支或运行期隐藏类型。

- 依据：annotations-reflection R5/R6（反射只读、不提供写入或注册能力）；checker 无引擎专用校验分支
- 约束 1：若引擎需要反射尚不提供的能力（如运行期注册类型、写回注解），SHALL 先在 annotations-reflection capability 立项，再回到本规格落地。
- 约束 2：引擎注解的未知名校验对齐 annotations-reflection R7 的当前行为（不报错、静默保留）。

#### 场景（目标）
- **Given** 引擎注册表初始化，**When** 遍历 `Reflection.types/functions` 读取注解，**Then** 全部组件/系统/复制信息来自反射元数据，无编译器注入的隐藏表。
