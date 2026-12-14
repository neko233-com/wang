# Wang 基础架构与执行总计划（现行）

> 这是当前唯一的开发与验收清单。基础规范以 [25 项契约](docs/foundation.md) 和 [OpenSpec](openspec/project.md) 为准；[PLAN-2.0.md](PLAN-2.0.md) 只管未来版本，不是第二份执行计划。旧版本保存在 Git 历史。
>
> 证据按提交和平台绑定。以下勾选指精确写明的范围，不表示该大项、Windows 整体、其他平台或产品发行已经验收。如果当前工作树不是最新 main，不能把主线证据当成当前工作树的结果。

## 0. 总进度与验收口径

自 2026-12-14 起，每次稳定推送报告**当前交付范围的总进度估算**、Windows 核心和其他四平台本轮验收状态。百分比按下列能力域加权：估算可按新证据修正，不是测试通过率、代码体积或小项数量。只把已完成并有对应证据的交付计入进度，不把子集测试当作完整契约关闭；编译器自举、游戏主机实现和不在范围内的产品发行不计入分母。

| 交付域 | 权重 | 2026-12-14 基线估算（已推送 7aa3257） |
|---|---:|---:|
| Windows 语言语义、检查与可执行 IR | 22% | 70% |
| Windows 运行时、内存、任务、热换与原生／宿主 | 23% | 60% |
| Wang 写的标准库、官方二方库、工具及消费样例 | 25% | 45% |
| Windows 可复现门禁、性能、长稳及交付文档 | 10% | 60% |
| Windows 完成后，macOS、Linux、iOS、Android 的真实验收 | 20% | 0% |

这份基线为**总进度约 46%，Windows 核心约 65%**；严格基础契约仅 1/25 整项关闭。Windows 核心按前两行权重折算。当前基线未完成通用异步、内存／生命周期、热更回收，也没有把库与工具迁移或其他平台验收算作完成；后续估算保留这些未验边界。

## 1. 长期红线：先完成服务游戏全生命周期的 Wang 语言

定位是工业游戏语言、运行时与工具链，覆盖客户端、服务器、引擎脚本、编辑器、生产工具、测试和发行流程。ECS、渲染、UI、物理、商业 SDK 和具体资源管线属于消费层，不进入语言内核。

1. **开发期热重载优先。** 热改保住可迁移的状态和清楚的回退；不要把开发机热重载、玩家侧远程更新和内容替换混为一体。
2. **正式 AOT 优先，不做编译器自举。** Rust 保留编译器、VM 和底层运行时；Cranelift 仍是正式原生后端。内置标准库、官方二方库、上层工具和应用逻辑用 Wang 写；只有必要的系统与平台原语留在 Rust 或原生层。检查后 Typed IR、目标描述、原生对象和链接/SDK 接口彼此隔离，并不承诺永远只有这一种后端。当前不增第二原生后端，也不恢复生成源码。
3. **一套语义与运行时，没有追踪式 GC STW。** struct 值、class 引用、唯一所有权、ARC/Weak/Arena、任务终态与错误共享契约。没有追踪式 GC 不是“没有停顿”；析构、调度、锁与分配单独量化。
4. **数据导向，成本可见。** 紧密值布局、连续内存、真实 SIMD、Span 与显式地域；装箱、分配、阻塞和不可重放等必须可检测，声明约束后不证明就拒绝。
5. **平台抽象先设计，当前仅五类平台。** Windows、macOS、Linux、iOS、Android；Windows 语言与运行时先闭合。游戏主机仅预留目标描述、SDK/ABI、链接和平台服务接口，不列入实现、工具采购、测试或发行。Web/Wasm、小游戏及其它 OS 不列当前交付；已存实验路径不成为主线门禁。
6. **面向 Agent 的短反馈周期。** 结构化诊断、增量、热换、程序状态/日志/测试通过同一工程接口。内部 IR 可演进，不承诺永久文件和 ABI。

- [x] Foshan 本机 `main` 是唯一开发与集成主线；车道从精确的 `main` 起步。按影响范围做局部测试，全部功能与重构落地才跑整仓；分阶段推送不冒充生产稳定签收。
- [ ] 完成 Wang 语言自己的语义、内存、IR/执行、运行时、ABI 和可编程工具才算底座完成。应用只用来证明语言现阶段的真实需要，不把新引擎功能、编辑器或商业发行提前当作语言任务。
- **允许彻底重构。** 不必为退役后端、旧布局、旧内部 ABI 和未承诺的格式保留兼容分支；必要时直接替换并重建消费方。未来正式公开的契约才按版本管理；不支持的旧数据显式拒绝，拒绝不得破坏活状态，不因“无历史包袱”省略安全和失败语义。

## 2. 基础契约：先做闭环，再谈生产完备

P0 优先锁定正确语义和最小闭环；P1 不得破坏 P0。下表的条目是关闭条件，§3 的勾选只是已经证明的子范围。详细规格在 [基础契约](docs/foundation.md) 和 [OpenSpec](openspec/project.md)。

| 状态 | 优先级 / ID | 关闭条件 |
|---|---|---|
| [ ] | P0 types | 强静态类型进入执行路径，DisplayName 只展示。不同来源同名类型、嵌套泛型与反射不碰撞；不让擦除或动态恢复伪造类型。 |
| [ ] | P0 memory | 值复制、引用共享、移动与借用分开；明确 ARC/Weak/区域寿命。悬垂、双释、区域释放后访问、跨线程非法引用有拒绝证据。 |
| [ ] | P0 layout | Size/Alignment/Offset 可查询，Vector3 验收 12、4、0/4/8；嵌套、固定数组、对齐、内联及引用成员析构逐项实测。 |
| [ ] | P0 ir | 真正共用已检查 Typed IR/CFG：求值次序、短路、错误边、转换、移动和清理。不能把只读查询当成可执行后端。 |
| [ ] | P0 generics | 按限定声明和有序类型元组单态化；仅布局、寿命、ABI 同构才共享。热路径消除装箱，通用约束/泛型类/递归/缓存另证。 |
| [ ] | P0 nullability | 非空默认，缺失用 Option；所有到达路径须先赋值。分支漏赋、零次循环、半构造须拒绝；可空语法另立规则。 |
| [ ] | P0 errors | 可恢复失败用 Result、缺失用 Option、编译失败用 Diagnostic、不可恢复用 Trap/Panic。早返回清理与诊断两端一致，不跨 C ABI 展开。 |
| [ ] | P0 memory-order | 发布/接收、锁释放/获取、终态/等待的先行关系及原子序明确。未证明的共享写或跨线程借用拒绝。 |
| [ ] | P0 runtime | 逐域统一字符串、容器、内存和任务行为；不允许多套标准库。共享原语、跨端向量、独立宿主接口及裁切有产物证据。 |
| [ ] | P0 reload | 稳定符号、布局指纹、状态 schema 各自独立；核对版本后原子发布。保留在途会话、拒绝新候选、释放旧代分别验证。 |
| [ ] | P0 numbers | 拒绝隐式有损收窄；定义回绕/移位/除零/边界、符号零、次正规、NaN、舍入、FMA 和归约，用金向量核对。 |
| [ ] | P0 abi | 内部调用同代有效；外部 C ABI 用独立版本、长度与拥有/释放约定。测试真正跨语言与不兼容拒绝，不能暴露内部对象。 |
| [ ] | P0 modules | 来源与锁定版本构成包身份；可见性、传递依赖和能力不互串，离线还原一致，保留根/裁切不靠名称猜测。 |
| [ ] | P0 strings | 不可变 UTF-8，清楚区分字节、Unicode 标量、字素和索引单位；非法编码、NUL、组合字符和边界逐项核对。 |
| [ ] | P0 containers | 固定数组、具体值的连续容器、内联与显式装箱；百万 float32 有效数据 4,000,000 字节，分配、容量和头部独立测。 |
| [ ] | P0 simd | SIMD128 实际向量，通道/对齐/未对齐语义和尾部边界明确；核对逐路 NaN/舍入和归约，数据路径不悄悄装箱。 |
| [ ] | P0 views | Span/Slice/Buffer View 带拥有者、范围、读写与生命周期。重分配、别名写、跨 await 或逃逸不可静默通过。 |
| [ ] | P0 determinism | 默认/确定性两种模式；固定随机种子/算法、注入时钟、稳定遍历、数学/归约、调度与 I/O 隔离；同输入 10,000 帧逐帧定位首次差异。 |
| [ ] | P0 tasks | wang func/Task/Channel/Cancellation/async 统一生命周期；父子树取消、失败、释放及终态一致，等待不占 worker，不用每次等待一个线程；按 [Task 生命周期迁移](openspec/changes/design-task-observer-retention/tasks.md) 验证观察者／调度引用分离和安全回收。另按 [启动参数所有权交接](openspec/changes/design-owned-task-invocation-handoff/tasks.md) 验证提交成功及拒绝时的清理；目前未实现这些回收；普通任务的双端失败差异按 [先清理后发布 Failed](openspec/changes/plan-checked-task-terminal-failure/verification.md) 收敛，并未完成。 |
| [ ] | P0 schema | 持久 SchemaId/FieldId 不等于字段名、偏移或对象地址；未知字段、显式迁移、删除墓碑、拒绝降级与损坏后无副作用。 |
| [ ] | P0 capabilities | 时钟、文件、网络、进程、FFI 等最小授权；编译与运行二次拒绝。反射、导入、插件、裁切不能绕过。 |
| [x] | P1 const-eval | [已验的必需纯标量子集](docs/const-eval.md)：128 个表达式访问、16 层、每帧最多 8 个标量，禁止宿主及 Wang 对象分配；同一整数规则，陷阱保留实际表达式位置。Windows 双端通过；不代表通用 CTFE 或其他平台。 |
| [ ] | P1 observability | 分配、采样、任务/符号、栈和调试信息可归因；真实运行计数与静态零分配契约相互核对。 |
| [ ] | P1 incremental | 缓存键包含内容、依赖接口、目标、工具版本、选项、授权与锁；坏缓存拒绝，冷/热输出一致，固定工程增量 p95 ≤1 秒。 |
| [ ] | P1 agent | 机器可读诊断/类型/布局/引用/AST/测试/allocations/ABI/schema/bench/migrate；带版本、范围、退出码及副作用边界。提案不等于命令已可用。 |

身份不能混用：TypeId 是编译器内部身份，SymbolId 属于声明，QualifiedName 来自实际包与模块，DisplayName 仅展示，LayoutHash 说明布局，SchemaId 管网络/存档/迁移版本。现有图内编号不能直接持久化。内部 AST、IR、对象表示和同代调用 ABI 可演进；公开语言、归档/字节码、外部 C ABI、协议及存档分别版本化。

实施顺序按修改成本而不是从易到难：F0 正式编译底座；F1 统一语义/IR；F2 内存/泛型/数据；F3 调度、确定性、运行时；F4 真实宿主、状态演进和 ABI；F5 Agent 工具、性能、增量与交付。各车道并行，接口与阶段门禁只设一套。

## 3. 已完成并可打勾的切片

| 证据 | 精确范围 |
|---|---|
| [Windows 稳定主线 20d7bce](https://github.com/neko233-com/wang/commit/20d7bcefb5bc4f1cb284f7a61fd4205fe540ef07) | NEKO233 x64：VM 和原生逐项匹配，各 56,337；4 个预期 VM 跳过、原生 0 unsupported、0 失败，217 项严格规格。日常只一轮，不算发布。 |
| [Win64 双渲染 009331d](https://github.com/neko233-com/wang/commit/009331d55988597bc55666906a50ad61f1dfa8db) | 真 Demo3D 场景、材质、键盘和玩法在独立嵌入宿主通过 WGL 与 D3D12；隐藏窗口实际 GPU 回读，重置逐字节一致。不是正式播放器换装。 |
| [Win64 完整性补充 59b3e86](https://github.com/neko233-com/wang/commit/59b3e863ea3f87ce1e6c6ca418fea64abba402c1) | NEKO233 x64：同一批 VM / 原生各 56,339，4 个预期 VM 跳过、0 失败/unsupported、221 项严格规格；并实测新增 Canvas 粒子与跨进程 Demo3D 存档。 |
| [Windows 稳定批次 cb265ea](https://github.com/neko233-com/wang/commit/cb265ea876f8991ae8e83d3ca896b9a5d8d9c176) | NEKO233 x64：VM / 原生各 56,344，4 个预期 VM 跳过、0 失败/unsupported、226 项严格规格；实际 Demo2D D3D12 精灵通过硬件回读。 |
| [Windows 稳定批次 217b65e](https://github.com/neko233-com/wang/commit/217b65e68bbcb2305a3a5e9695986d0c1d8c59fd) | NEKO233 x64：VM / 默认 PE 分别 56,352，四个预期 VM 跳过、0 失败／不支持，240 项严格规格；本机 C 和 .NET 验证均通过。 |
| [Windows 稳定批次 c1c0381](https://github.com/neko233-com/wang/commit/c1c038198d3f1b597da0c24f0b62d39e359e5d48) | NEKO233 x64：VM／默认 PE 按用例身份各 56,370，通过同一批次 .NET 和 C 验证；四个预期 VM 跳过、0 失败／不支持，267 项严格规格。不是整个 Windows 语言验收。 |
| [Windows 稳定批次 0fe210b](https://github.com/neko233-com/wang/commit/0fe210b174c95c4f2b4fdd22a066533a00cc4c80) | NEKO233 x64：VM／默认 PE 按身份各 56,372，四个预期 VM 跳过，0 失败／不支持；真实 C、.NET 与单独的私有 IOCP 验证通过。 |
| [Windows 稳定批次 5a224a7](https://github.com/neko233-com/wang/commit/5a224a749a76b1f9c25df0534d24528abbcb7b8e) | NEKO233 x64：VM／默认 PE 按身份各 56,373，四个预期 VM 跳过，0 失败／不支持；真实 C、.NET 与独立私有 IOCP 双确认均通过。 |
| [Windows 稳定批次 2e85dc0](https://github.com/neko233-com/wang/commit/2e85dc0d165d1f91dc65a73cdc94c183b2e76c5d) | NEKO233 x64：VM／默认 PE 按身份各 56,378，四个预期跳过、0 失败／不支持；一轮本机门禁，真实 C 和 .NET 均通过。 |
| [Windows 稳定批次 9b16440](https://github.com/neko233-com/wang/commit/9b164404e42592a074839acb6100d0afc8c7aaac) | NEKO233 x64：VM／默认 PE 按身份各 56,378，四个预期跳过、0 失败／不支持，真实 C／.NET 与新增实际计时器、监听专项通过。 |
| [Windows 稳定批次 df56498](https://github.com/neko233-com/wang/commit/df5649893271042602d0772c7598a1ff28f54102) | NEKO233 x64：VM／默认 PE 按身份各 56,379，四个预期跳过、0 失败／不支持，真实 C／.NET；新增同模块叶函数直调专项。 |
| [Windows 稳定批次 010f0ff](https://github.com/neko233-com/wang/commit/010f0ff739ceb1599ed28f7f5f60942d6bc636bd) | NEKO233 x64：VM／默认 PE 按身份各 56,381，四个预期跳过、0 失败／不支持，真实 C／.NET、独立 Task 基线均通过。 |
| [Windows 稳定批次 f93dbab](https://github.com/neko233-com/wang/commit/f93dbab653fd861be216afbab3cc8e7bf0b93e2c) | NEKO233 x64：VM／默认 PE 按身份各 56,381，四个预期跳过、0 失败／不支持，真实 C／.NET、万帧回放与私有 Task 父边专项通过。 |
| [Windows 稳定批次 02840b3](https://github.com/neko233-com/wang/commit/02840b34c58cd275ef016c21bbcb797781e0f237) | NEKO233 x64：VM／默认 PE 按身份各 56,381，四个预期跳过、0 失败／不支持，真实 C／.NET、单项目 JSONL 和原生按值 SIMD 专项通过。 |
| [Windows 稳定批次 6f89020](https://github.com/neko233-com/wang/commit/6f89020c59999afab8f3120536949e1cdd2e3074) | NEKO233 x64：VM／默认 PE 按身份各 56,381，四个预期跳过、0 失败／不支持，真实 C／.NET 与离线路径锁专项通过。 |
| [Windows 稳定批次 d0ec00f](https://github.com/neko233-com/wang/commit/d0ec00f1a7c83767cdc24d82a7acac07b03cdf5b) | NEKO233 x64：VM／默认 PE 按身份各 56,382，四个预期跳过、0 失败／不支持，真实 C／.NET 与只读局部紧密值数组专项通过。 |
| [Windows 稳定批次 1133eba](https://github.com/neko233-com/wang/commit/1133ebae50ce85e7c3c297d0a1bb2dcd845dfe3b) | NEKO233 x64：VM／默认 PE 按身份各 56,383，四个预期跳过、0 失败／不支持，真实 C／.NET、紧密值数组行替换与 Task 参数通过。 |
| [Windows 稳定批次 a811c02](https://github.com/neko233-com/wang/commit/a811c02e970ccd1f6c52a0413fa7d60b023605e4) | NEKO233 x64：VM／默认 PE 按身份各 56,383，四个预期跳过、0 失败／不支持，真实 C／.NET 与嵌套导入源码诊断通过。 |
| [Windows 稳定批次 e028ccb](https://github.com/neko233-com/wang/commit/e028ccb3d2d1f26523453f0c3330c6cc037c5d62) | NEKO233 x64：VM／默认 PE 按身份各 56,386，四个预期跳过、0 失败／不支持；真实 C／.NET 与泛型比较、Round 专项通过。 |
| [Windows 稳定批次 b365033](https://github.com/neko233-com/wang/commit/b365033eb43a5727ca3cc0ac626a87142ec98741) | NEKO233 x64：VM／默认 PE 按身份各 56,386，四个预期跳过、0 失败／不支持；真实 C／.NET、CLI 内容监听与受检普通 Task 叶函数通过。 |
| [Windows 稳定批次 8f11910](https://github.com/neko233-com/wang/commit/8f119104ef26032cbba7e4c6d761a2ef011b3b8a) | NEKO233 x64：VM／默认 PE 按身份各 56,387，四个预期跳过、0 失败／不支持，真实 C／.NET，原生内容热换与寄存器 match 专项通过。 |
| [Windows 稳定批次 dd2098a](https://github.com/neko233-com/wang/commit/dd2098a006f4ccaa2359dc35b812b91d4e22039e) | NEKO233 x64：VM／默认 PE 按身份各 56,387，四个预期跳过、0 失败／不支持，真实 C／.NET，关联 Task 叶函数错误传播专项通过。 |
| [原生 MSI](docs/validation/windows-x64-compiler-msi-4b341e1.md)、[Hub](docs/validation/windows-x64-hub-views-4b341e1.md)、[Editor](docs/validation/windows-x64-editor-headless-4b341e1.md) | 证据精确绑定 4b341e1：Wang 编译器 x64 MSI 实际建包、只读解包并编译执行；Hub 无窗口实际项目视图；Editor 无窗口 VM / 原生各 42 项和直接生成 GUI PE。没有安装或真实窗口操作。 |

- [x] **S01** 共用部分已检查执行计划：表达式基础运算、分支/循环、调用操作数、赋值次序、构造、模式/字段/序列、数值失败边、部分任务失败控制。见 [语句 IR](docs/executable-statement-flow.md)、[数值行为](docs/numeric-failure-edges.md)。
- [x] **S02** 全宽有/无符号整数语法的已验范围：显式 uint64 数值上下文与 int64 最小值，超范围报可定位诊断；binary32/64 位转换和纯 Wang [endian 浮点包](docs/binary-float.md)按数值规范处理负零、次正规数和 NaN。
- [x] **S03** [受检标量泛型](docs/specialized-scalar-generics.md)已生成真实私有签名，包括限定的具体类方法、单类型参数的同模块无环转发，以及可分别推断两个标量类型参数的自由函数，并实测同型整数加法与位宽回绕；不是任意约束、泛型类、接口派发或无限递归。
- [x] **S04** 已检查的整数内联 Option/Result、Result.Try 和资源清理；私有载荷覆盖 bool 及有符号/无符号 8–64 位宽，窄布局不变，64 位载荷与分支标记分开。不是任意载荷、容器存储或公开 ABI。
- [x] **S05** [SoA](docs/soa.md)、显式 SIMD128 和受限同步读窗口（含受检的跨模块直接只读函数）；固定种子粒子 10,000 帧回放双端一致。不是任意负载确定性或通用容器无分配。
- [x] **S06** [受限任务续体](docs/resumable-task-join.md)真实休眠、取消、清理和进程排空；条件分支、计数回边、受检 break 和单标量累积，都有 Windows VM/PE 证据。计数循环的受检有限选择规则能在同一个 PC 等待两个经核对且不相同的任务；非奇偶序列也通过实测。动态选择及普通 async 通用状态机仍未完成。
- [x] **S07** [热更](docs/hot-reload.md)的版本拒绝、状态回滚、C/.NET 入口；Windows 固定 Demo3D 的新 WNGR1 存档恢复后，6 帧共 408 个 float64 值逐位一致；四类坏输入保持旧活态。不是 BES1 兼容、正式产品存档或通用热更。
- [x] **S08** 真实隐藏宿主演示：固定 Demo3D WGL/D3D12；固定 Demo2D 的 WGL / D3D12 动态精灵和默认 Canvas 粒子均有原渲染器在真实硬件的证据。World 粒子、可见表现和正式应用交付仍未验证。
- [x] **S09** 包锁和受限稳定符号、类型/布局/IR 只读查询；Windows 可选复用已检查的 COFF，仍会重查与重链。不是全链路增量。
- [x] **S10** Windows x64 自链接启动/插件兼容拒绝、可选显式宿主、原生 GUI 子系统与不弹控制台的子进程经过实测。编译产物与有窗口产品行为分别记录。

以前的 Linux 证据只属于其原提交，例如 [c817ca8 双平台本机记录](docs/validation/local-ci-c817ca8.md)；不得把早期 Linux 结果抄到当前 Windows 候选。跨平台继续等待 Windows 功能签收。

- [x] **S11** 私有整数 Result 不装箱，保留完整成功值和有符号/无符号 64 位错误；受检 Result.Try 可跨紧凑/宽布局传播，单次求值并在提前返回时清理。不是通用宽泛型或公开 FFI。
- [x] **S12** 固定 Demo3D 的独立候选引擎装入新归档后，实际交接保留位置、得分和已拾取状态，执行新行为；三类坏候选都保留旧活会话。这是宿主事务原型，不是同 VM 自动更换、BES1/BPK4 兼容或正式客户端发布。

- [x] **S13** 两份计划和现行规格已去掉对退役后端的正向依赖。活跃增量不再要求旧导出方式；历史档案、显式拒绝测试和独立宿主迁移记录保留。

- [x] **S14** 受检 float32x4 寄存器切片：构造、逐路加乘、常量索引取路；VM 与默认 Win64 原生一致，原生确有独立向量加乘指令。暂不承诺自动向量化、融合、公共向量 ABI、装箱、通用存储或跨平台。
- [x] **S15** [紧密嵌套值布局](openspec/changes/archive/2026-12-14-pack-nested-value-structs/verification.md)：内嵌 Pair 的 Point 实测大小 12、对齐 4，直接字段偏移 0/8；Windows VM / 默认 PE 证明按值复制、求值顺序和无别名。上限 16 层 / 4 个标量叶字段；不是固定数组、公开 FFI 或引用成员析构。
- [x] **S16** [受限计时器](openspec/changes/add-windows-task-after-ms/verification.md)：Windows VM / 默认自链接 PE 各用单一的单调时钟计时器调度器；`Task.AfterMs` 实测 0–60,000 ms 字面量、最多 256 个挂起计时器、取消与排空。65 个计时器加一条休眠续体时 PE 线程数 1→2→1；不是托管、热更、任意 delay 或跨平台支持。

- [x] **S17** [部署目标策略](openspec/changes/unify-wang-archive-target-policy/verification.md)：归档部署描述和原生目标三元组严格分开；Windows 实测冷/热宿主和插件入口按同一策略验收，兼容当前移动归档编码，不表示 iOS/Android 已验证。

- [x] **S18** [限定泛型槽](openspec/changes/infer-qualified-generic-free-functions/verification.md)：受限普通自由函数按具体类型实例化；错误的 U → T 在源码拒绝，不包括通用约束或泛型类。
- [x] **S19** [布尔值转整数](openspec/changes/align-checked-bool-integer-casts/verification.md)：八种整数目标均为 false→0 / true→1，且只求值一次。源码 VM、归档和 Windows PE 一致。
- [x] **S20** [反射字段初始化](openspec/changes/prove-reflection-field-defaults/verification.md)：会产生半初始化对象的类在检查阶段或 VM 分配前拒绝，不是通用非空数据流。
- [x] **S21** [源码监听内容失效](openspec/changes/archive/2026-12-14-watch-source-content/verification.md)：同尺寸同时间戳的改动仍重查；未改模块复用，冷／热结果一致，不覆盖归档热更或增量延迟门槛。
- [x] **S22** [退休字段的类型约束](openspec/changes/pin-retired-record-wire-types/verification.md)：真实 C 宿主接受旧字节，拒绝改标签并保留活状态；不是任意迁移。
- [x] **S23** [原生目标配置查询](openspec/changes/centralize-native-target-catalog/verification.md)：CLI 与 AOT 共用目标别名和工具链选择；实测 win64 生成 PE。其余目标只列配置，游戏主机预留。

- [x] **S24** [Unicode 字符串 Trim](openspec/changes/align-unicode-string-trim/verification.md)：原生与 VM 同样识别 25 个 White_Space 字符，只裁首尾并保留 NUL、组合字符和其他边界字节；不改变大小写、归一化或数字解析。
- [x] **S25** [向量布局查询](openspec/changes/expose-float-simd-layout/verification.md)：int32x4 与 float32x4 同为 16 字节、对齐 16、通道偏移 0/4/8/12，具有不同类型标识，不构成外部 ABI。
- [x] **S26** [直接局部 arena 生命周期](openspec/changes/check-ended-direct-arena-frames/verification.md)：End 后的 Get/Alloc 在普通检查报 E_ARENA_ENDED，覆盖分支和回边；不做通用别名或跨函数寿命证明。
- [x] **S27** [浮点向量缓冲区](openspec/changes/checked-float32x4-byte-access/verification.md)：未对齐 16 字节真实 XMM 读取／写入，与 VM 原始位模式逐字节一致；越界不部分写入，不支持裸指针或通用 memview。
- [x] **S28** [源码热更权限事务](openspec/changes/source-watch-policy-transaction/verification.md)：新代码和缩小后的权限一起提交，扩大权限要求重启；失败保留原代码、原权限和状态，不撤销已运行旧任务或已发句柄。
- [x] **S29** [动态计时器](openspec/changes/check-runtime-task-deadline/verification.md)：Windows VM／默认 PE 接受运行时 int32；动态越界返回失败 Task、不注册计时器，类型化状态区分范围或容量；托管、跨平台及通用异步 I/O 仍未完成。

- [x] **S30** [强制常量求值](openspec/changes/enforce-bounded-const-eval/verification.md)：`@ConstEval` 的零参标量函数由同一有界求值器验证；VM 和原生共享常量，副作用、越预算和陷阱编译拒绝，保留实际位置。
- [x] **S31** [单只读字段泛型类](openspec/changes/instantiate-readonly-generic-classes/verification.md)：由标量或字符串构造实参推断真实的类型和 getter；不同声明与类型隔离，错误赋值在检查阶段拒绝，不覆盖通用泛型类。

- [x] **S32** [普通源码 UTF-8 BOM](openspec/changes/preserve-wang-source-encoding-marker/verification.md)：可识别一个文件开头编码标记；格式化保留，字节区间和可见列分别准确。源码、归档与默认 Windows PE 一致。
- [x] **S33** [本地项目清单失败关闭](openspec/changes/reject-unreadable-project-manifest/verification.md)：发现的坏清单或不可读清单不视为缺失；独立源码保留正常行为，热更拒绝坏配置并保留旧代码和权限。
- [x] **S34** [Unicode 17 默认大小写](openspec/changes/pin-default-unicode-string-casing/verification.md)：VM 与 Windows PE 同源表，覆盖一对多和希腊词尾 sigma；没有区域特例或归一化，未使用大小写转换的程序不带表。

- [x] **S35** [固定长度内联数组字段](openspec/changes/archive/2026-12-14-checked-inline-fixed-array-fields/verification.md)：固定 int32／float32 字段置于值结构中，实测大小 12、对齐 4、偏移 0/8，Windows VM 与原生的构造顺序和按值复制一致。仅支持常量索引，不支持独立数组值或动态写入。

- [x] **S36** [VM 弱引用诊断表维护](openspec/changes/bound-vm-diagnostic-weak-registry/verification.md)：十万个短寿命容器不请求快照时，遗留表槽保持在批量上限内，仍保留唯一活槽；释放大批对象后快照准确。不代表 RSS、分配字节或环自动回收。

- [x] **S37** [泛型类的效应标注](openspec/changes/validate-effects-on-generic-class-members/verification.md)：即使类型未实例化，被省略的成员也不能吞掉错误的标注；固定种子 VM／PE 结果一致，不保证取消后返回值或全局调度确定性。
- [x] **S38** [Embed 句柄隔离](openspec/changes/isolate-embed-value-handles/verification.md)：真实 Windows C 宿主拒绝跨引擎和已退休值句柄，保留输出及引擎状态；有效同引擎句柄继续工作，公开 ABI 版本没有变化。

- [x] **S39** [受检双通道等待](openspec/changes/check-windows-channel-select-pair/verification.md)：Windows VM／默认 PE 检查有限的同型整数通道，不消费消息；已等待的任务取消后不返回可用下标。实际 PE 的两个等待周期无额外等待线程。不是通用 select、跨平台或异步 I/O。

- [x] **S40** [Result.Try 的临时强引用释放](openspec/changes/check-result-try-strong-temporaries/verification.md)：已证明不保留的整数读取调用在进入 Ok／Err 分支前释放临时 Rc／Arc，保持求值顺序；未证明的内联所有权拒绝，不扩大 FFI、借用或一般调用承诺。
- [x] **S41** [原生对象缓存等价权限](openspec/changes/canonical-native-policy-key/verification.md)：等价 allow／deny 的重排与重复仍命中而不重新生成，真实权限成员变化仍失效，拒绝优先；实测 COFF／PE 字节一致，不声称达成增量延迟目标。

- [x] **S42** [实际寄存器 VM 切片](openspec/changes/run-checked-scalar-register-programs/verification.md)：已验证的 int64／bool 自由函数使用私有扁平指令，不持有 AST 操作数；实测源码／归档 VM 与 Windows PE 一致，10 次调用中 5 次进入寄存器路径。循环、写入、任务、监听等保留原路径，不是完整字节码 VM 或公开格式。

- [x] **S43** [Weak 升级的局部引用语义](openspec/changes/align-weak-upgrade-rc-authority/verification.md)：从 Arc 降级的 Weak 升级时，VM 与原生都返回共用控制块的局部 Rc；生命周期与计数一致，过期仍为空，不新增跨线程权限。

- [x] **S44** [寄存器 VM 的有符号区间循环](openspec/changes/execute-checked-register-ranges/verification.md)：验证受控回边和所有入边的初始化，实测局部赋值、嵌套 break／continue 和提前返回；Windows 源码、归档与 PE 精确一致。while、无符号区间和 Task 仍不在该路径。

- [x] **S45** [源码监听检查复用](openspec/changes/archive/2026-12-14-checked-source-watch-session/verification.md)：重新验证来源、锁文件和权限后，等价输入复用同一已检查生成；7 模块的本机调试样例，9 次未选配置修改跳过检查。不是长期磁盘缓存或整体 p95 门槛。
- [x] **S46** [具体类的反射字段写入](openspec/changes/check-literal-reflected-field-writes/verification.md)：字面量字段名按实际声明校验类型、宽度和只读权限，输入只求值一次；不存在的字段不修改对象。不是动态反射或未知接收者的保证。
- [x] **S47** [寄存器 VM 的 while](openspec/changes/execute-checked-register-while/verification.md)：布尔条件每轮重新求值，验证器证明条件支配和寄存器初始化；Windows 源码与归档各观察到 16 次寄存器调用，输出与真实 PE 一致。
- [x] **S48** [严格有符号十进制](openspec/changes/parse-checked-signed-decimal/verification.md)：32／64 位按各自边界严格解析，支持定义的 Unicode 首尾空白；VM ／默认 PE 对 68 组无效对照均拒绝，不改变浮点解析。

- [x] **S49** [私有 Windows IOCP 原型](openspec/changes/prototype-private-windows-local-io/verification.md)：专项测试用 32 个待完成读取证明内核完成、父级取消与确认后抑制发布；实测复用一个 reactor，线程和句柄可排空。这是测试中的内核基础，未启用公开语言 API 或通用异步 I/O。
- [x] **S50** [显式 binary32 转换](openspec/changes/preserve-checked-binary32-casts/tasks.md)：向 float32 的显式转换先舍入再允许提升；有符号及无符号整数直接舍入，不经过 float64。三条 Windows 执行路径按位一致，不扩大到浮点算术。
- [x] **S51** [寄存器 VM 的无符号整数](openspec/changes/execute-checked-register-unsigned/verification.md)：uint8/16/32/64 的同宽运算保留回绕、高位比较和除余语义；Windows 源码与归档各观察到 14 次寄存器调用，并与实际 PE 对照。混宽转换不纳入该执行路径。
- [x] **S52** [私有 Windows I/O 的退场](openspec/changes/prove-private-local-io-retirement/tasks.md)：持续的 reactor 提交读写，发起线程退出不再误取消；截止时间、真实外部中止及 IOCP 丢失区分终态，读写分别确认后才释放资源。仅测试内核，尚未公开。
- [x] **S53** [Weak 的非空类型边界](openspec/changes/type-weak-integer-upgrade-option/verification.md)：Weak<int64>.Upgrade 返回 Option<rc<int64>>，Some 复用原控制块，过期为 None，裸 Rc 赋值由检查器拒绝；源码、归档与实际 PE 验证传参和析构。未扩展到任意 Option 引用。
- [x] **S54** [实际语义修改的 Windows 监听基准](docs/watch-semantic-windows.md)：0fe210b 调试版、51 模块、25 次真实值变化都重查，并与冷进程结果逐次相同；重建到发布 p50/p95 为 59/83 ms，写入到观察发布为 144/163 ms。仅该样例，不关闭 P1 全工程门槛。
- [x] **S55** [窄有符号整数的寄存器执行](openspec/changes/execute-checked-register-narrow-signed/verification.md)：int8/16/32 的同宽二元运算保留符号、回绕和最小值除以 −1；Windows 源码及归档各观察到 8 次真实寄存器调用，默认 PE 结果一致。未扩大到混宽与转换。
- [x] **S56** [Windows 原子内存序](openspec/changes/check-atomic-order/tasks.md)：int64 与 bool 在 VM 和 MSVC PE 实际使用指定序；CAS 成功／失败序分开，错误组合先拒绝、状态不变。包含发布／接收并发测试，不代表任意共享写或其它平台已验。
- [x] **S57** [仅启动计时器的程序排空](openspec/changes/drain-timer-only-native-root/tasks.md)：根函数可以丢弃 Task 句柄，进程退出仍须完成计时器；默认 PE 现在与 VM 一致，无任务程序不会引入排空。
- [x] **S58** [受限函数体复用](openspec/changes/reuse-closed-watch-bodies/verification.md)：需显式启用；只重放受限、无外部依赖的 int64 函数体类型结果，声明和整图语义仍重验。固定样例每次复用 392/501 个函数体，100 次实际修改都与冷运行一致，未证明整体延迟收益。
- [x] **S59** [同模块标量叶函数直调](openspec/changes/execute-direct-register-leaf-calls/verification.md)：寄存器值直接传入已验证且不再调用其它函数的叶函数，保持原有调用深度、定位、统计和失败次序；源码与归档实测直调，并与默认 Win64 PE 对照。跨模块、递归及不满足条件的调用保留原路径。
- [x] **S60** [已定型 binary32 的四则运算](openspec/changes/preserve-checked-binary32-binary-width/tasks.md)：两个已定型 float32 的加减乘除先按 binary32 执行，外层提升不改变内层舍入。VM、归档和默认 Win64 PE 按位对照；真正混合宽度和字面量仍沿既有规则。不是 FMA、SIMD 或归约契约。
- [x] **S61** [原生 UTF-8 错误位置](openspec/changes/native-utf8-byte-error-offset/verification.md)：字节缓冲或视图转换为字符串失败时，Windows VM 与实际 PE 报告同一个相对字节偏移；十六组无效对照，合法的 NUL、组合字符、补充平面字符保持原样。不是通用文件或字素契约。
- [x] **S62** [Task 私有生命周期基线](openspec/changes/observe-private-task-lifecycle-baseline/verification.md)：普通任务的通道同步与根排空在 VM／同一 Wang 对象的 PE 上区分待完成工作与注册表终态；排空后无待处理工作、仍保留 129 条终态记录。不是活别名计数，也未实现回收。
- [x] **S63** [万帧回放的首个可见分歧](openspec/changes/diagnose-particle-replay-first-frame/verification.md)：同一显式相位在源码 VM 与默认 Win64 PE 产生逐字节一致的 10,000 条坐标记录；不同相位定位第 1 帧，中途改动定位第 5,000 帧。仅验证样例可观察的加权坐标，不是通用状态确定性。
- [x] **S64** [Task 终态解除调度父引用](openspec/changes/detach-terminal-task-scope-edges/verification.md)：子任务完成通知被消费时解除自己的父引用；嵌套完成、别名、晚取消和子失败在 Windows VM／默认 PE 实测。仅移除终态的调度引用；没有回收注册表记录或启动参数。
- [x] **S65** [单项目检查的 JSONL 诊断](openspec/changes/emit-single-project-check-jsonl/verification.md)：错误流不再混入普通文本；保留原位置、字段、行顺序和退出码。文件或配置错误也仅输出一条无位置的 JSON 诊断；不改文本模式或单文档 JSON 查询。
- [x] **S66** [按值 float32x4 的 NoAlloc](openspec/changes/noalloc-float32x4-values/tasks.md)：仅已有按值 SIMD 运算获准；Windows 原生位置积分的 Wang 堆计数为 0，对照创建对象确实有分配。仍拒绝经调用读写 SIMD 缓冲区，不代表进程零分配或浮点确定性。
- [x] **S67** [离线路径依赖锁的一致性](openspec/changes/validate-local-path-dependency-locks/verification.md)：get／update 和 check 校验所选子项目锁；失败不改写父子锁，纯路径项目不创建或改写根锁。Windows 两个本地项目实测，保留混合 Git 锁行为及路径不可冒充固定身份。
- [x] **S68** [只读局部紧密值数组](openspec/changes/local-packed-pod-record-arrays/verification.md)：嵌套值结构按 12 字节步幅存储，2／8 项分别为 24／96 字节有效载荷；源码、归档和默认 Win64 PE 验证按值取出与越界。已验场景原生 Wang 堆分配为零，VM 预热后不扩容；不支持通用动态数组、写入或逃逸。
- [x] **S69** [普通 Task 启动的参数顺序](openspec/changes/observe-checked-ordinary-task-invocation/verification.md)：Windows VM／默认 PE 核对标量及 Arc 参数只求值一次、按源码顺序；借用参数在工作期间相对多一份持有，新的直接参数没有额外外部持有，Join 后回到原基线。不代表绝对计数一致、拒绝路径或回收。
- [x] **S70** [局部紧密值数组整行替换](openspec/changes/replace-packed-pod-record-rows/verification.md)：var 局部定长数组先求右值，再求有符号下标，确认边界后只写目标行的 12 字节；VM／归档与实际 Win64 PE 对照验证，旧副本和相邻行不变。无公开数组 ABI、复合赋值或逃逸。
- [x] **S71** [所选导入文件读错的定位](openspec/changes/locate-selected-import-io/verification.md)：导入无法打开或读取时，保留指向实际导入语句的文件、字符列和半开 UTF-8 区间；Windows 嵌套导入及本地包入口专项通过。根入口错误仍无位置，未改 JSON 版本。
- [x] **S72** [普通 Task 捕获的编译计划](openspec/changes/plan-ordinary-task-captures/verification.md)：Win64 现用同一有序计划区分已核对标量、借用 Arc 保留和自有 Arc 转交；已有默认 PE 与本地目标对象逐字节不变。未调整拒绝、清理、回收或其它 Task 路径。
- [x] **S73** [同型泛型标量比较](openspec/changes/specialize-checked-scalar-equality/verification.md)：有限普通泛型相等／不等按具体标量生成，Windows VM、归档和实际 PE 复用普通浮点比较，正确区分 NaN 并认正负零相等。拒绝不受支持的混宽等输入；不开放任意泛型。
- [x] **S74** [Math.Round 的原始半值比较](openspec/changes/round-original-binary64-fraction/tasks.md)：比较原始小数部分，避免先加半值造成错进位；保留负零、不误改已为整数的大数。源码、归档与 Win64 PE 按位核对；不改其它 Math 或浮点提升规则。
- [x] **S75** [CLI 归档监听按内容识别](openspec/changes/archive/2026-12-14-archive-watch-content-identity/verification.md)：Windows 上仅变更时间戳不会重启；修改同大小同时间戳的归档可生效，不兼容候选保留原状态，恢复可更新。只涉及 CLI 归档监听，不改变宿主／移动接口或保证总体热更开销。
- [x] **S76** [受检普通 Task 叶函数失败](openspec/changes/recover-checked-ordinary-task-leaves/verification.md)：特定无捕获调用在 Windows VM／默认 PE 先清理已初始化 Arc 再公布 Failed；未关联的父任务仍可完成。普通未获证明调用仍走原路径，未统一所有 Task 错误，未开放公开 ABI 或回收。
- [x] **S77** [原生玩家按归档内容热换](openspec/changes/native-player-archive-content-identity/verification.md)：实际默认 Win64 玩家不因只改时间戳重启，相同时间戳和大小的新包能接管，不兼容包保留旧会话。仍保留 NativePlugin 校验、一次性入口和原 ABI；未验移动端。
- [x] **S78** [寄存器标量 match](openspec/changes/execute-checked-register-match/verification.md)：有限的整数／布尔、末尾无守卫通配和已受检的守卫共用 MatchPlan。主体只求值一次，未选分支不执行，错误不重跑；测试中源码和归档各有 16 次寄存器调用，输出与实际默认 PE 一致。未扩展任意模式或公开字节码。
- [x] **S79** [受检关联 Task 的失败](openspec/changes/recover-checked-scoped-task-leaves/verification.md)：Windows 上符合条件的 LaunchScoped 叶函数把 Failed 汇入父任务而不取消兄弟；父级随后取消时，等待的兄弟收到取消，父级仍保留此前的失败。相同叶函数的普通 Launch 保持无关联，未扩大到通用取消竞态、所有任务或公开 ABI。
- [x] **S80** [受检浮点除余不会 panic](openspec/changes/prove-nontrapping-float-divrem/tasks.md)：NoPanic 接受已检查的 float32／float64 除法、取余及局部复合赋值；IEEE 无穷／NaN 等既有结果不变，整数未知除数、NaN 有序比较及调用副作用仍分开检查。Windows 源码、归档与默认 PE 位结果一致。
- [x] **S81** [只读字节窗口的标量 match](openspec/changes/admit-checked-match-in-read-windows/verification.md)：现有受检窗口读取器复用精确的整数／布尔 MatchPlan，静态审查所有语法分支及守卫，要求末尾无守卫通配。Windows 源码、归档和默认 PE 输出一致；同一缓冲区的 64 次匹配不增加 Wang 原生分配计数。未扩大借用、布局或公开 ABI。
- [x] **S82** [词法关键字契约](openspec/changes/pin-canonical-keyword-contract/tasks.md)：锁定 29 个保留拼写、`val` 与 `let` 共用标记、`go` 保持标识符、`func` 只在相应语法位置作为可选标记。十个数值短名仍提示规范全称；Windows VM／默认 PE 正例一致，六个非法输入的诊断逐字节相同。没有改变调度或语言语义。
- [x] **S83** [源文件热更：首次缺失依赖恢复](openspec/changes/recover-missing-local-watch-import/verification.md)：在同一目录补存可解析的本地 `.wang` 依赖，可从原失败尝试触发重新加载；候选检查失败时保留原 VM 和热状态，删除依赖边后不持续探测旧文件。只监测符合条件的缺失叶文件是否出现，不扩大包、Git 或目录监测。
- [x] **S84** [match 的空 Option 推断](openspec/changes/contextual-none-match-results/verification.md)：没有显式预期类型时，已受检的空 `Option.None()` 从其他一致的标量 `Option` 分支取得载荷类型，不依赖分支顺序，也不提前执行守卫或结果。单独／全空仍默认 `Option<bool>`；冲突类型及非法调用保留诊断。Windows 源码、归档和默认 PE 对拍一致。
- [x] **S85** [私有命名载荷枚举](openspec/changes/execute-private-named-payload-enums/verification.md)：同模块私有同步函数支持 2–16 个 `Case()`／`Case(int32)` 变体、构造、传参与返回；受检匹配共用名义类型、标签、绑定和穷尽检查。Windows 源码、归档与默认 PE 一致；无打印对照中 Wang 原生堆分配计数为零。不开放公开 ABI、集合存储、异步传递或热更状态布局。
- [x] **S86** [同一工程内导入命名载荷枚举](openspec/changes/import-local-named-payload-enums/verification.md)：受检的直接相对源码导入可以共享可见枚举的构造与匹配，同一声明的别名保持相同名义类型。Windows 源码、归档、默认 PE 输出一致，裁掉仍被使用的定义模块时拒绝生成。未开放跨模块载荷传参、包导入或宿主 ABI。
- [x] **S87** [工作区测试归属](openspec/changes/archive/2026-12-14-scope-workspace-test-ownership/verification.md)：`test --all` 的 VM、原生和分组列举共享成员归属。父子各一条只运行两条；严格模式中无自有测试的父包失败，子包仍独立运行一次。普通目录／单文件、锁和依赖解析不变。
- [x] **S88** [Wang 标准库的 float32 大小端字段](openspec/changes/binary32-endian-fields/verification.md)：四个纯 Wang 接口读写固定四字节，保留负零、次正规值和无穷；数值 NaN 规范化，原始位可用整数接口原样传输。Windows 源码、归档与默认 PE 一致，非法窗口拒绝写入，既有 float64 和整数接口不变。
- [x] **S89** [同工程源码公开函数传递载荷枚举](openspec/changes/call-source-public-payload-enums/verification.md)：已受检的直接文件导入可同步按值传入及返回同一可见名义枚举，包括只返回枚举的工厂。Windows 源码、归档与默认 PE 一致；载荷函数保留编译内本地符号，C 宿主调用在副作用前拒绝。未开放包、宿主 ABI、任务或间接调用。
- [x] **S90** [CSV 多行批量编码](openspec/changes/add-csvstream-batch-encoding/verification.md)：`encode_rows` 复用单行规则，保留行序、引号、Unicode、尾空列和 CRLF，空表输出空串；全部行只拼接一次。Windows 源码、归档、默认 PE 一致，非法参数仍拒绝，不修改读取器。
- [x] **S91** [布尔和 uint32 命名枚举载荷](openspec/changes/type-named-enum-bool-uint32-payloads/verification.md)：沿用私有 64 位表示，匹配先检查标签，再按声明类型绑定；无载荷、`false`、零与最高位全部区分。Windows 源码、归档、默认 PE 对拍，已受检的源码跨文件传参及原 int32 保持正确。未扩大公开 ABI 或归档格式。
- [x] **S92** [CSV 读取成功后的终态](openspec/changes/preserve-csvstream-finish-success/verification.md)：成功结束后迟到的非空或空输入仍报告 `finished` 和原位置，但之后再次结束仍是空成功。最后一行只产生一次，结束前真实语法、截断和限额错误仍保留。Windows 源码、归档与默认 PE 一致。
- [x] **S93** [四路浮点有序比较与选择](openspec/changes/compare-select-float32x4/verification.md)：受检比较生成 `int32x4` 的 -1／0 掩码，任一路 NaN 先报错；选择按非零掩码取整路，保持实参从左到右各求值一次。Windows 源码、归档与默认 PE 对拍，NEKO233 实物反汇编确认打包比较／选择；未改变 ISA 选择或公开 ABI。
- [x] **S94** [任务内创建本地计时等待](openspec/changes/resume-locally-produced-deadline/verification.md)：受检可恢复任务的起始片段只创建一次局部 int32 计时器，并在已发布作用域中挂起等待；等待期间不占工作线程，取消时清理计时与任务且不运行后续片段。Windows 源码、归档、默认 PE 及受控探针通过。未开放普通 async 入口迁移、任意任务生产或 I/O。
- [x] **S95** [Win64 单调微秒与静默 SoA 观测](openspec/changes/observe-quiet-soa-frame-loop/verification.md)：默认 PE 支持现有 `Time.NowUs`，只在使用时保留 QPC/QPF；同一原生程序初始化与静默万帧计数相同，计时开销单列。这不是整个运行时零分配、硬实时保证或跨端验收。
- [x] **S96** [整数实参的泛型推断](openspec/changes/infer-contextual-generic-integers/verification.md)：同一槽位的已知整数类型可为字面量提供上下文，保持准确的符号和位宽，与实参顺序无关。越界及不同实参类型仍拒绝；Windows 源码、归档与默认 PE 一致。
- [x] **S97** [纯 Wang 总进度工具](openspec/changes/report-weighted-plan-progress/verification.md)：`tools/progress` 用明确评分计算各域加权估算，另列同 SHA 的自带 Windows 验收记录，不用通过数推算总进度。实际 Windows 源码、归档与默认 PE 输出一致。
- [x] **S98** [直接执行的首个失败回归](crates/wang-cli/tests/native_first_failure.rs)：普通源码 VM 和默认 Win64 单独执行的程序在首个数值错误处停止，无后续参数或被调函数效果。只增强既有语义的回归证据，原生 `@test` 继续执行问题尚未关闭。
- [x] **S99** [单次源码运行的 JSONL 诊断](openspec/changes/fix-source-run-jsonl/tasks.md)：显式 JSON 格式下源码单次运行的查找、检查、初始化与运行时错误可被逐行解析，保留程序输出与退出码；不改变 watch、归档或默认文本模式。
- [x] **S100** [写入调用方缓冲区的 Wang 分帧](openspec/changes/write-framing-into-buffer/verification.md)：大小端定宽及 varint 前缀沿用原有线格式，短窗口失败不改写目标。Windows 源码、归档及默认 PE 对拍。
- [x] **S101** [多成员工作区的显式输出隔离](openspec/changes/isolate-workspace-build-outputs/verification.md)：`build --all -o` 为成员分配确定性独立输出，包含同名包。工作钩子前拒绝不能使用的目标。普通单成员与默认输出保持不变。
- [x] **S102** [归档热更仅在实际提交后报告生效](openspec/changes/confirm-archive-reload-commit/verification.md)：坏候选不报告生效并保留旧程序，后续合法候选提交时才报告。已验证 Windows 同一运行进程的行为；未重写迁移语义。
- [x] **S103** [宿主模块路径消歧](openspec/changes/resolve-embed-module-paths/verification.md)：显式模块路径优先，短文件名只在唯一时可用；歧义立即拒绝并保留宿主输出与应用状态。真实 Windows C 入口验证；不改变 ABI 布局。

## 4. 语言先行的执行路线与开发约束

1. **L0 · 先定后实现：** 统一 Checked Typed IR/CFG、值布局/生命周期、内部与外部 ABI、运行时原语和平台中性目标入口；保留经证明的实现，撤掉重复语义。任何后端能力成功必须能按当前版本重新构建。
2. **L1 · Windows 语言闭环：** 完成寄存器字节码 VM 的可执行语义、正式 Cranelift AOT、静态与动态 FFI、值/泛型/空值/Result、SIMD/Span、Task/Job 调度与异步 I/O、反射/AOT 元数据和可裁切运行时。当前源码 VM 与有限任务、IR、向量证据只勾受证范围，不把寄存器 VM、通用 async I/O、Job 或函数换代写成已有。
3. **L2 · 反馈闭环：** 内容哈希依赖图、复用编译进程、可取消的增量请求和可复现输出；代码/Schema 按安全点与版本化派发热换，以跨代所有权保护在途帧。统一源级诊断和 VM/AOT 调试/分析。JIT 仅后续选项，不挡 Windows 的语言闭环，不进受限发行剖面。
4. **L3 · 五类目标验证：** 活动 PC 目标为 Windows、macOS、Linux，移动为 iOS、Android。首验 Windows x64，Windows 语言闭合后才用本机 Kiri 验静态 Linux、实际 macOS、实际 iOS/Android 系统 SDK 与真机。CPU 分层单独记证，不把交叉编译/头部当实机；游戏主机仅接口保留，不参与门禁。
5. **L4 · 产品后排：** 实际消费者测试界定语言边界，但不优先开发新的渲染、关卡、引擎工具、发行或商业 SDK。语言和目标闭合后才排编辑器、RHI/资源热更、实装、部署及产品发布；外部仓库操作另外授权。

参考能力归并到同一执行表：Typed IR/寄存器 VM/Cranelift/异步 I/O/Job 系统归 L0–L1；Ownership/ARC/Weak/Arena/Pool、值类型、SIMD128、Span、单态化、NoAlloc、Null/Result、确定性归 §2；函数级热换、Schema 迁移、版本化派发、增量编译、守护进程、可复现构建、元数据、裁切、调试器/Profiler、Agent API 归 L1–L2。JIT 属后续评估，Web/Wasm 不在当前交付；不另建“三十项都已支持”的表。

## 5. A–H 剩余工作

### A. Rust 语言底座与 Wang 标准库、工具
- [ ] **A-core** 完成 [能力缺口](docs/roadmap.md) 与 25 项契约的实现和验收；检查器、VM、Cranelift、嵌入各自边界可证。
- [ ] **A-lib** 逐项审计内置库，能用 Wang 表达的库逻辑迁入源码，宿主保留最小平台原语；禁止用薄包装冒充迁移。
- [ ] **A-tools** 对库、测试框架、工具和 App，用正式工具链从干净源码构建；真实外部消费、改源重建、错误、依赖和打包逐项验证。

### B. 语言、类型和诊断
- [ ] **B01** 源码区间/Unicode、标识符、注释、各种数字及边界、原始/插值/字节串、优先级和恢复；稳定诊断码、建议与 JSON。
- [ ] **B02** 各宽度整浮点、提升/窄化、常量、越界/零除/NaN、空值、枚举、数组、切片、只读集合、值/引用和相等规则。
- [ ] **B03** 类/构造/默认值、接口继承和方法集、静态成员、可见性、重载、扩展方法、委托和闭包捕获。
- [ ] **B04** 泛型函数、类和方法各自类型参数；约束、推断/显式实例化、递归、缓存和泛型数学；公开接口与静态抽象边界明确。
- [ ] **B05** 载荷枚举/模式穷尽、列表/切片模式、解构、迭代和查询；统一 Result 传播、延迟清理和异常边界。语法变化按兼容性提案交付。
- [ ] **B06** 注解、反射元数据、动态构造/调用、可见性与裁切保留根，脚本/包/插件共用检查规则。

### C. 运行时、内存与互操作
- [ ] **C01** 普通引用、唯一所有权、移动、借用、生命周期、析构、弱/原子/区域对象、无 GC 模式；拒绝悬垂、跨域逃逸和错误释放。
- [ ] **C02** 通用真 async/await、调度与任务组、通道选择/背压、超时取消、线程局部、锁和原子序；单线程宿主边界。
- [ ] **C03** FFI 安全类型布局、调用约定、静态/动态导入、回调、资源归属和错误；C ABI 多实例/容器、生命周期、版本拒绝及卸载。
- [ ] **C04** 模块更换/迁移钩子及在途任务、原子回滚、旧代码回收；分开验证 VM、宿主插件、保存/恢复及真实引擎的更新。
- [ ] **C05** 跨线程栈、内存、采样、跟踪、泄漏与死锁诊断的 VM、AOT 和工具入口。

### D. 原生编译、链接与裁切
- [ ] **D01** 源码/模块图/检查/IR/生成/链接分层；稳定身份及源映射，只有版本化数据跨公开边界。
- [ ] **D02** 工程发现、依赖锁、构建和测试发现对 Wang 工具可用；复用正式前端，不复制词法类型和格式逻辑。
- [ ] **D03** 补齐 Cranelift 代码生成、目标文件、符号、重定位和调试信息；通过业务/宿主/平台，Wasm 单独验收。
- [ ] **D04** 使用 Rust 编译器从干净 Wang 源码构建库、工具和 App，按需重建、打包与回滚；底层分配、平台胶合与运行时可用原生实现，不需要 Wang 编译器自行重建。
- [ ] **D05** 依赖、权限、初始化和目标限制贯穿导入、特化、反射、调用、链接、插件和装载；拒绝优先。
- [ ] **D06** 运行时/资源按模块及能力域拆分；空程序、单模块、真实应用检查代码、数据、库、初始化及产物尺寸。

### E. 可选内置库
- [ ] **E01** 数值与基础：数学、泛型数值、大整数、十进制/复数、位运算、确定随机、排序搜索、迭代与集合。
- [ ] **E02** 文本与国际化：UTF-8/16、Unicode 规范化/字素、正则/分词、模板/格式、时区/夏令时、日历与定时。
- [ ] **E03** 字节/零拷贝视图、定宽/变长编码、JSON/有序 JSON、YAML/XML/CSV/TOML/URL/Base、压缩归档与限额。
- [ ] **E04** 路径/VFS、权限、文件链接、原子替换和锁、观察、进程/管道/信号、环境、终端与嵌入资源。
- [ ] **E05** IP/DNS/TCP/UDP、本地套接字、TLS 证书、HTTP 与流、代理/Cookie、WebSocket、RPC、连接池与关停。
- [ ] **E06** 审查通过的安全随机、摘要、HMAC/KDF/AEAD、签名/密钥交换、证书和密钥格式；标准向量与错误边界，不自造生产算法。
- [ ] **E07** 日志、指标/追踪、配置参数、断言/Mock、属性测试/模糊、基准、覆盖率、分析和文档。
- [ ] **E08** 图像/文本格式、数据管道、可组合序列、可观测并发、状态迁移和模块体积解释。窗口/GPU 不塞进编译器，独立由宿主与 wang-gui 负责。

### F. 官方二方库与包
- [ ] **F01** [27 库](libraries/libraries.json)逐个核对真实独立源码、清单、版本、许可、消费和回归。先 redis/mysql/cache/guava；其余缺证据不得勾选。
- [ ] **F02** MySQL、Redis、Kafka、PostgreSQL、ORM 优先：真实隔离服务的握手、认证、TLS、协议、池、事务/位点、超时/取消、重连和错误。
- [ ] **F03** [其余二方库](docs/library-roadmap.md)区分通用原语与适配层，各有 VM、native、Wang 消费工程和最小依赖证据。
- [ ] **F04** Git/tag/rev/path、传递依赖、工作区、锁及校验、离线还原、冲突可解释、升级与回滚；发布服务不进语言核心。

### G. 工具与实际应用
- [ ] **G01** CLI 脚手架/脚本/任务/钩子、工程诊断、增量、可复现构建、清单、依赖图和版本。
- [ ] **G02** 单一格式化标准、跨工作区 LSP、补全/重构/调试/测试/覆盖/分析；同步 Rider/IntelliJ、VS Code、OpenIDEA、TS API。
- [ ] **G03** 真实命令行、常驻服务、二方库、热更插件与最小宿主消费工程，验证语言 VM／AOT、Windows 子进程和宿主行为。BlackEngine 与 Windows Editor 的产品验证不挡 Wang 语言签收，另按 §13；不维护 BlackEngine-Hub。
- [ ] **G04** 样例、双语说明、语言和库文档、迁移、站点、下载与安装一致；上架、签名、注册和发布另行授权。

### H. 平台与分发
- [ ] **H01** Windows x64 语言闭环后，Kiri Linux x64 static musl 与 Apple Silicon 原生各运行，保留准确独立证据。
- [ ] **H02** 桌面 CPU 变体 Windows ARM64、Linux ARM64 static musl、macOS x64 独立验证；iOS 和 Android 先真实 ARM64 设备。CLI/SDK、源码构建和目标执行分开。仅五类 OS；不验游戏主机/Web。
- [ ] **H03** 干净隔离目录、工具链锁定、故障注入、资源预算、长稳/性能和安装升级/回滚；仅清理由本次拥有的资源。

## 6. 工作树与文件职责

| 范围 | 职责 |
|---|---|
| 语言前端、布局、IR、VM | 同一类型契约，公共 AST/检查/IR 文件先协调，失败保持定位。 |
| Cranelift、运行时、FFI | 宿主与默认目标分测，改变底层对象须证明可复现并核对嵌入 ABI。 |
| 标准库、工具、消费项目 | 首选纯 Wang；独立项目所有权和发布边界不混入主仓。 |
| 集成与验收 | 隔离车道上各自验证，原业务工作树保留；同一候选聚合后执行门禁、复读远端再推。 |

## 7. 本机门禁

稳定候选在 Windows x64 开发者 PowerShell 运行：

    pwsh -NoProfile -File ./scripts/verify-main.ps1 -Jobs 5 -Stable

开发与重构阶段只做受影响的 Rust/Wang 测试组、对应 OpenSpec 和必要的真实目标产物；不调用整仓 `verify-main.ps1`，无论是否加 Stable。Windows 功能和计划内重构落地后，才用同一干净 SHA 跑整仓 Stable／Deep 并读回收据。Windows 完整签收后用 Kiri/Docker 验 Linux 静态 musl，真实 macOS 环境验 Darwin；随后按 §5 H 验移动真机。不把 GitHub Actions 当日常依赖。

## 8. 正确性和兼容性门禁

- [ ] **G1 全量对拍**：用相对路径与函数名核对同一语料；目标上严格对照解释器串/并行和 native。每项有正、边界和负例，新增/删除、允许的跳过与显式拒绝均说明。
- [ ] **G2 行为**：hello、class、tour、gc、interface、coroutine、logging、跨模块/库包/错误；比退出码、原始 stdout、stderr、文件和热更状态，仅排除确定的非语义时间戳。
- [ ] **G3 失败**：非法 UTF-8、深度/超大字面量、零除、溢出/越界、导入环、坏归档、资源耗尽都可定位，无宿主崩溃、越界或挂死。显式 Panic 独立统计。
- [ ] **G4 升级**：以本架构正式冻结的黄金样本和受承诺版本验证 API/CLI/锁/包/ABI。退役格式不必继续兼容；在检查阶段明示拒绝且保留活状态，不悄悄重读为新数据。

## 9. 长稳、故障和性能线（尚未签收）

| 验收 | 最低线 |
|---|---|
| 解析与装载 | lexer/parser/checker/formatter、JSON、归档各至少 100,000 个确定或变异输入，记录单次时限/内存；0 非预期崩溃、超时、越界。 |
| 并发与隔离 | 单/多 worker、取消、超时、关通道、并发 FS 授权各 100 轮，无丢事件、死锁、串权限或残留线程/句柄。 |
| 热更与恢复 | 固定负载至少 1,000 次新旧替换/失败回滚，注入坏包、签名/ABI/字段错和在途帧；0 丢请求、重复、脏读或错迁。 |
| 服务长跑 | VM 和承诺的原生宿主各 72 小时；预热 1 小时后逐分钟采样，末小时 RSS 中位数不超过首稳态小时 110%，无持续增长；静置句柄/线程回基线。 |
| 性能与资源 | 同机同构建预热后至少 5 轮中位数；VM tour 相比冻结基线回退不超过 20%；字符串 100 万/200 万/500 万次无 AV，RSS ≤同负载 Go 2 倍、耗时 ≤3 倍，另外查临时串/环/模块卸载。 |
| 工程回归 | 代表性纯 Wang 服务和最小独立游戏循环／宿主夹具的固定输入重放逐帧、逐事件或摘要一致；记录构建、吞吐、延迟、峰值与产物大小。 |

长期研发效率目标（尚未签收）：冻结真实工程，百万行普通增量 ≤1 秒；函数热改 p95 ≤50 ms，UI/配置变化 p95 ≤100 ms，主线程热换附加 p99 ≤0.5 ms；常规受支持修改不重启进程，受 NoAlloc 约束的热路径堆分配 0，追踪式 GC 停顿 0（仍计析构、调度、锁与分配的尾延迟）。产品长期门槛再做 100,000 次热更零状态损坏和 168 小时服务长稳；不增加日常回归轮数。

## 10. 发布签收

- [ ] 同一候选通过 PLAN §2 的具名契约、PLAN §4 的 L0–L3、PLAN §8 G1–G4 和 §9，以及正式冻结发布所需的三次干净完整复验；日常稳定批次不采用这个次数。
- [ ] 五类 OS 分别验证承诺的 CLI/SDK 分发、源工程和真机输出。桌面 Windows MSVC、Linux static musl、Darwin 测应支持的 x64/ARM64；iOS/Android ARM64 真机。Linux 核静态，Windows 核净 PATH、自链接与插件；非当前平台不计门禁。
- [ ] server/app/lib、显式 VM 包、插件、工作区、裁切、嵌入多实例和至少 27 库逐项签收；实验路径不计当前发行。
- [ ] OTel 到实际 collector；模块禁用覆盖编辑器/检查/构建/运行；固定工程增量检查 p95 ≤1 秒。
- [ ] 双语文档、规格、站点、CLI/安装命令、候选版本和资产一致；桌面安装包及 SHA256SUMS、iOS/Android 合法的应用构建与真机分发包；各端安装/切换/回滚和校验失败不切换。具体包装数量随承诺的 CPU 和产品版本列明。发布、签名、标签另行授权，禁止覆盖历史资产。

## 11. 如何关闭清单项

记录唯一归属（例如 PLAN §3 S05、PLAN §2 numbers、roadmap L02，不用无前缀重编号）、规格场景、目标、工具链、精确提交/干净状态、CLI 和产物摘要、命令/种子、预期/实际/退出码、日志、回归用例与复核。仅核准真实证据对应的独立范围；部分完成继续拆小项而不勾总项。失败先保留现场，缩减复现，按受影响范围复验；缺环境、原型、前代提交或跳过项一律保留未勾。

## 12. 换机接手清单（本轮十包后停止）

本轮是交接点，不是 Windows 功能签收或五平台发布。当前总进度加权估算 **约 49%**，Windows 语言核心 **约 67%**，其余四个平台本轮正式验收 **0%**；按 §0 权重，最新能力域估分为 73／62／48／63／0，底座 **1/25** 项整体验收，未关闭的继续按 §2。不要把本机回归数量或 P01 私有原型记成正式功能完成。

### 本轮交付与未完成

- [x] P02 微秒时钟/安静 SoA、P03 独立原生首错回归、P04 Wang 调用方缓冲区分帧、P05 工作区输出隔离、P06 泛型字面量推断、P07 热更生效反馈、P08 宿主模块路径、P09 JSONL 诊断、P10 纯 Wang 进度工具：对应 §3 S95–S103，各有本机专项证据，在同一候选跑一次整仓验收后推送。
- [x] P01 私有类型化异步原型的验证、源补丁和迁移说明已交接：[正式语义迁移说明](docs/ordinary-async-migration-proposal.md)、[源补丁和复验方法](docs/handoff/private-typed-async/README.md)。
- [ ] P01 正式普通异步启动和类型化 await：仍未合入产品路径。
- [x] P03 [原生同步用例首错与恢复](openspec/changes/propagate-native-case-failure/verification.md)：保留首因与已初始化资源的清理，不执行失败后的副作用，同一测试进程继续下一例。异步任务隔离、机器异常和逐例超时不在本次范围。

### 下一台电脑的顺序

1. **从远端 main 接手。** 在下一台机器获取 main（已有干净克隆用 git pull --ff-only），先用 `git status --short` 确认工作树干净；用 `git rev-parse HEAD` 对照 `git ls-remote origin refs/heads/main` 的 SHA。不要复制旧机器的 target、build、Git worktree 或缓存。按 AGENTS.md 准备仓库固定的 Rust/MSVC 与 PowerShell，再用对应源码脚本重建 Windows AOT 运行时；有疑问先跑相关 smoke，不需要为接手机械增加整仓回归。
2. **先关闭普通异步的核心子集（§2 tasks、§5 C02）。** 用迁移清单把已证实同步的示例改成 fn 或显式阻塞操作，不留永久第二套语义。先实现类型化的直接排队/返回、一个受检等待与结果交接；源 VM、冷归档、实际 Win64 PE 均要证明成功、失败及取消，挂起不占 worker，作用域取消和子任务排空后才发布结果。再扩展跨 await 的局部、通道背压、真正异步 I/O 和热换在途帧；没有闭环不勾整项。原生测试的失败传播要能在原用例结束后运行下一例，同时保住首个错误；不得靠为每个正常用例启动进程来修复。
3. **并行关闭 Windows 语言和运行时契约（§2、§5 B/C/D）。** 优先补通用值/引用与生命周期、泛型/反射、完整可执行 IR 和诊断、并发任务与原子序、真实热换代际回收/状态 schema、裁切/宿主 ABI 和确定性。每一项写明旧证据、剩余范围、受检正反例和可复验的真实 Windows 双端具体产物。NoAlloc、尾延迟和无追踪式 GC 停顿分别证明。
4. **并行收口 Wang 源码的库与工具（§5 A/E/F/G）。** Rust 底座不自举；必要平台原语保留底层，其余标准库、官方二方库、上层工具和应用逻辑用 Wang 写，不能用薄包装充当迁移。按独立库的真实消费者、权限、构建/重建、裁切、离线锁、错误与恢复逐项补齐。工具先复用正式前端、版本化诊断和测试发现，已证的进度工具可用来计算估算。
5. **Windows 完整签收后才开其他四端（§5 H、§8–10）。** 先同一候选收齐 Windows 功能、长稳、错误/取消、可复现制品与正式硬契约，再统一验证本机 macOS、Kiri/Docker Linux 静态 musl、iOS/Android ARM64 实机。Android 到时核对真实项目产物 ELF/包对齐与 16 KB 真机运行；iOS 分开核对当前 SDK/商店、目标部署和真机。只为游戏主机预留接口，不核验主机或 Web。签名、上架、发行仍需单独授权。
6. **交付方式。** 本次换机后的规则见 §13：并行工作包先做局部组测试，功能和重构全部完成才跑整仓。阶段提交与最终生产签收分别标注，不跑日常 GitHub Actions。

### 未随 main 迁移的本机状态

- [x] 主仓 `main` 与 P01 源补丁已交接；十包验证基线是 [`ef76048`](https://github.com/neko233-com/wang/commit/ef76048f9e60138d8f331e1cd03bc12a56c9a8d3)。本轮仅维护忽略规则与计划，不增加功能进度；不把后续文档提交当成重新跑过 Windows Stable。
- [ ] 独立库：NEKO233 的 `wang-cache`、`wang-guava`、`wang-mysql`、`wang-redis` 均有未提交源码或测试。主仓只追踪 [目录清单](libraries/libraries.json) 和 [说明](libraries/README.md)；拉取主仓不会带走这些改动。换机前保留原盘，等独立仓写入获准后再逐库审查差异、验证 VM / Win64 原生及实际消费者，按各自仓库提交与推送。MySQL、Redis 的真实服务验证与离线协议用例分开，不把本地 smoke 当正式验收。
- [ ] 旧实验树和暂存：嵌入迭代器字符串、Task 门禁耗时、原生测试失败传播、原生缓存各有本机草稿；先对当前 `main` 与相关正式契约去重，再按优先级复现有用的部分。其他旧运行时实验和两份旧 stash 原样留在旧机，不自动套用；不要恢复退役后端、旧二进制或未验收的实现。
- [ ] 若接手编辑器，使用 `git submodule update --init -- editors/jetbrains editors/openidea editors/typescript editors/vscode` 拉取主仓固定的提交。注册项目按需初始化；独立官方库使用 `pwsh -NoProfile -File ./scripts/sync-libraries.ps1`，没有复制本机修改的作用。

### 换机后开工勾选表

按下表执行并在满足退出条件时打勾；具体合同仍以 §2、§5、§8–10 为准，不重复维护另一套进度。

- [x] **0.** Foshan 的干净基线为 `5a1b905`，Rust 1.100.1／VS 2022 MSVC 14.44。源码 CLI 和运行时在本机重建后，`examples/hello.wang` 的源 VM 和真实 Win64 PE 都输出 `hello wang, total = 10`。只做冒烟，未跑整仓。编辑器或独立二方库按需准备。
- [ ] **1.** P01 普通类型化异步：先实现直接排队与类型化结果。源 VM、冷归档、Win64 PE 对照成功／取消／失败、挂起不占线程、scope 排空；再扩大语义覆盖。
- [x] **2.** P03 原生同步用例失败传播：VM 与真实 Win64 PE 对照首因、禁止后续副作用并在同一进程继续下一例。OS 异常、挂死与异步隔离仍未签收。
- [ ] **3.** Windows 语言契约：收口类型、布局与生命周期、泛型与反射、可执行 Typed IR/诊断、运行时任务与原子序；用正例、边界、拒绝用例及真实 VM/PE 记录签收。
- [ ] **4.** Windows 运行模型：热换回滚、在途与旧代回收，宿主 ABI／裁切与增量确定性；按 §9 分别证明分配、帧尾延迟与长稳。
- [ ] **5.** Wang 库、工具与消费者：先随语言主线签收必要的 stdlib、工作区/依赖及诊断工具，再验独立库、实际服务和最小宿主消费工程。BlackEngine 产品不作语言前置。Rust 编译器不自举。
- [ ] **6.** Windows 功能与重构落地后才跑整仓 Stable 和相应门禁；签收后再跑 Kiri/Docker 静态 musl、真实 macOS、iOS/Android 真机矩阵。日常不跑 GitHub Actions。
- [ ] **7.** 按 §10 单独验收正式发行，平台签名／标签／上架另行授权；游戏主机仅预留接口，不纳入验收。

## 13. Foshan 开发与最终生产签收

- **开发机与车道。** Wang 开发只在 Foshan 的指定工作树及其隔离车道。标准 Git 与 MSVC 从本机读取；若 PATH 中 Git 包装器不支持命令，使用已安装的 Git for Windows。独立模块同时开工；共享定义先冻结接口和文件所有权，先合底层再合消费者。使用 GPT-6.3 Astra，目标并发上限 20；受实际容量、依赖和硬件约束，空位释放后补下一包，不开重复车道凑数。
- **开发期。** 每包先修源和对应契约，运行受影响的局部测试组、记录命令／SHA／通过／失败／跳过和未承诺范围。同一候选上的相关组可合并复用编译产物；不跑全 workspace、整仓 Wang VM/native 或跨平台矩阵。未经整仓验收的阶段提交不得标为生产稳定。
- **最终期。** 所有 Wang 功能与必要重构落地后，才冻结 Windows 候选，按 §2、§5、§8–10 收齐整仓、压力、长稳和真实产物证据。Windows 签收后，Linux 用 Kiri/Docker 静态 musl，macOS 用真实 Mac 和对应 SDK／CPU，移动端用 ARM64 真机。五类 OS 证据各自算，不以编译成功替代运行或安装。以必做清单关闭及正式验证证明 100%，不是单纯测试数量；估算仍按 §0，范围变更注明，不把历史数据当新机结果。
- **产品边界。** 可用小型宿主验证真实 C／.NET、运行时热换、裁切和 ABI，但不提前开发引擎。Wang 达到生产稳定后才进入 BlackEngine 和 Editor；Windows 使用独立 Windows 版本，直接启动引擎／编辑器，工作流参考 Godot。BlackEngine-Hub 不再维护、不进验收、不依赖它启动或安装；历史代码与证据保留，不动其他仓库。
- **进程与资源约束。** 所有会启动后台进程的局部组都设超时与 `finally`／RAII 清理，等待退出并复核本批拥有的进程树；以启动时取得的句柄，或 PID、启动时间和独立工作树共同认定归属。禁止按进程名批量杀进程，未能确认归属的交由维护者。重型 Cargo 组先以每车道 2 个编译 jobs 并按资源排队，测试和编译不同时机械占满所有核。

### Foshan 首批局部交付

加权估算 **49.42%（约 49%）**、Windows 语言核心 **68.38%（约 68%）**、其余四平台本轮正式验收 **0%**；按 §0 权重记录 74／63／49／64／0。全契约进度仍为 **1/25**；正式普通类型化 async、原生测试进程失败传播和整仓验收还未关闭。

- [x] [VM 受检 Join 的终态保留](openspec/changes/preserve-vm-resume-outcome/verification.md)：内部不再过早把完成、失败、取消和环拒绝压成同一布尔；不改变公开返回，不开启普通类型化 async。
- [x] [同步调用方迁移第一段](openspec/changes/migrate-synchronous-wang-callers/verification.md)：五个纯 Wang 文件不再使用伪异步语法；两份契约样例和所有真正可挂起的用例保留。
- [x] [字符串／字节转义报错定位](openspec/changes/locate-literal-escapes/verification.md)：精确定位原 UTF-8 上的非法转义，覆盖 BOM、多字节字符及插值，不改语法。
- [x] [热更恢复无效 UTF-8 新依赖](openspec/changes/recover-invalid-utf8-watch-import/verification.md)：只修复新依赖后可在同一进程重载，未纳入语法缓存的失败字节仍参与观察。
- [x] [UTF-8 调用方缓冲区](openspec/changes/utf8-buffer-windows/verification.md)：新增纯 Wang 标量写入、区间读取和流式区间校验，非法窗口不部分写入。
- Foshan 局部组合验证：三个 Rust 测试组共 103 通过、0 失败、1 个预期忽略；三个 Wang 文件在 VM 和实际 Win64 PE 各 14 通过，0 跳过、0 不支持。五个变更规范各自通过严格验证。局部 VM／PE 组带期限，完成后无新增运行中的 Wang 进程。不代表整仓、跨平台或发行签收。
### Foshan 第二批局部交付

按 §0，能力域估算 75／66／51／66／0，即**总进度 51.03%，Windows 核心 70.40%，其余四平台本轮正式验收 0%**。整体验收仍是 1/25 项基础契约；P01 正式普通类型化异步、Windows 整仓以及最终发布仍未签收。

- [x] [原生同步测试首错恢复](openspec/changes/propagate-native-case-failure/verification.md)：同一个 PE 内继续下一用例，不为每例启动进程；与 VM 核对首因、初始化失败和资源释放。
- [x] [Windows 测试进程回收](docs/validation/windows-x64-resumable-process-limits.md)：构建、执行、标记、输出排空与等待退出均设期限；只操作本批私有的作业与进程句柄。进程加入私有作业前仍有一个启动竞态，不把该脚本当成隔离边界或宣称任意子进程都能拦截。
- [x] [冷归档重检任务等待与活跃局部](openspec/changes/prove-cold-continuation-recheck/verification.md)：按归档本身重新绑定任务目标和 spill，不复用旧投影；不代表普通 typed async 已启用。
- [x] [稳定原生对象清单](openspec/changes/stabilize-runtime-asset-manifest/verification.md)：排序、相对路径、转义与缺失的 Windows 运行时对象提示；不自动切换到 VM。
- [x] [VM 反射字段检查](openspec/changes/resolve-dynamic-field-write-identity/verification.md)：按真实类身份执行字段与只读检查，未知对象显式拒绝；未扩大 native 动态反射。
- [x] [Git 锁消除歧义](openspec/changes/reject-ambiguous-git-lock-rows/verification.md)：相同依赖与来源的重复锁记录在访问缓存前拒绝；保留本地路径优先。
- [x] [纯 Wang 定宽整数编码](openspec/changes/put-fixed-width-integers/verification.md)：1–8 字节、有符号与无符号、LE／BE 写入调用方缓冲；无法写完整时拒绝且不改目标。
- Foshan 合批局部组合：Rust 32 通过，Wang VM 和默认 Win64 PE 各 22 通过，另有进程管理 5 项与真实可恢复任务 VM／PE 各 2 个夹具；六个变更各自通过 OpenSpec 严格检验。全部局部组无新增残留 Wang 进程。未运行整仓、跨平台或 GitHub Actions。

当前并行写代码与编译分开调度。连接或内存不稳定时，重型 Cargo 组最多同时启动两个，每组从 `-j 2` 起；其余已准备测试排队，不降低语言开发车道数。

### Foshan 第三批局部交付

按 §0，估算 76／68／52／67／0，即 **总进度 52.06%，Windows 核心 71.91%，其余四平台本轮正式验收 0%**。整体验收仍是 1/25 项基础契约；P01 正式普通类型化 async 仍不勾选。

- [x] [编译期防止异步返回值被丢弃](openspec/changes/protect-async-worker-results/verification.md)：按已解析的声明令返回值类型可查，拒绝会丢弃结果的不受支持调用形式；不改当前 Unit 续体或启用通用类型化结果。
- [x] [保留 Windows 原生任务终态](openspec/changes/preserve-windows-resume-outcome/verification.md)：任务登记先后与排空路径都保存终态，只在现有受检 Join 处投影旧 Bool。未更改公开 ABI，未交付通用结果载荷。
- [x] [热更入口原子预检](openspec/changes/preflight-restartable-hot-entry/verification.md)：无有效入口的应用候选被拒绝且保留活动项目；具名宿主库仍可独立执行，后续合法版本可接手。复验包括 32 轮换代的已退休、被替代和被拒绝项目释放，不等同长期压力。
- [x] [纯 Wang CSV 处理限额](openspec/changes/bound-csv-chunk-and-row/verification.md)：每块先按字符数限额，超限后可继续重试；输出按引用转义及分隔符成品大小预检（字符上限，不是字节或 NoAlloc 承诺）。
- [x] [Foshan 子进程先隔离再启动](docs/validation/windows-x64-resumable-process-limits.md)：在实测的 pwsh 7.7／.NET 11 上先挂起，加入并验证私有作业后才放行；不允许入组失败后偷偷执行。缺少这组接口的旧版本保持明示限制。
- Foshan 合批：13 项 Rust 局部测试、CSV VM／PE 各 15、真实任务 VM／PE 各 5 组及四项严格变更规范通过。专测确认 128 个挂起帧不增加执行线程数且线程身份不变，两个组合验证均无新增 Wang 残留。未运行整仓、跨平台或 GitHub Actions。

### Foshan 第四批局部交付

按 §0，能力域估算 77／69／53／67／0，即 **总进度 52.76%，Windows 核心 72.91%，其他四平台本轮正式验收 0%**。整体基础契约仍为 1/25；未计入隔离原型与跨平台。

- [x] [VM 只消费一次受检 Join 交付](openspec/changes/guard-vm-await-delivery/verification.md)：过期、重复、错位或缺失的恢复结果不能回退成同步成功；保留既有取消和作用域排空。不是公开的类型化任务接口。
- [x] [纯 Wang VFS 相对键](openspec/changes/validate-virtual-path-keys/verification.md)：限制原始与合并后的 UTF-8 长度，拒绝根之外与有歧义的名称；只定义词法逻辑路径，不等于宿主权限。
- [x] [Win64 PE 展开记录裁切](openspec/changes/trim-dead-packed-unwind-edges/verification.md)：仅保留活代码归属与确实引用的展开表项；真实合成 COFF 经默认链接器生成 PE，检查节、引用和保留的导入，不将夹具裁切量当作商业程序体积收益。
- Foshan 合批局部验证：任务 12 通过、1 个预期忽略；COFF 5 通过；VFS 源码 VM 和原生 PE 各 8 通过，0 失败或不支持；三个变更 OpenSpec 严格验证通过，未新增残留 Wang 进程。未运行整仓、跨平台或 GitHub Actions。
- [ ] P01 普通类型化异步的最小 `int32` 子任务在另外的隔离候选已验证源码 VM／冷归档／真实 Win64 PE 输出一致，默认版拒绝实验归档。本批未启用、未推送实验代码，仍需失败与取消、ABI 迁移及更广的正式契约。

### Foshan 第五批局部交付

按 §0，能力域估算 77／70／54／68／0，即 **总进度 53.34%，Windows 核心 73.42%，其他四平台本轮正式验收 0%**。整体基础契约仍为 1/25；未把迁移清单或实验功能算作已发布的能力。

- [x] [锁文件热更基线](openspec/changes/bind-watch-baselines-to-validated-locks/verification.md)：用本次实际验证的锁字节或明确缺失状态建基线，不把稍后读取的未验证内容误报为已接受。也处理 Windows 已校验的 canonical 缓存根。
- [x] [保留配置数字原文](openspec/changes/preserve-config-number-text/verification.md)：显式启用时，`4.20`、超 64 位数量等原样进入 JSON 字符串；文档、行预算提前检查并可重试。默认解析及旧订单调用行为不变。
- [x] [普通异步迁移清单与回退](docs/ordinary-async-cutover.md)：29 个续体文件、57 处启动、109 处等待。登记通道转交、丢弃句柄、恢复体再次启动、祖先环和归档隔离；只通过源码清单审计，行为门槛仍未签收。
- Foshan 合批局部组：Windows 锁基线 4 项通过，配置与旧订单例的 VM／默认 PE 各 14 项通过，三个规范分别严格校验，未新增残留 Wang 进程。未运行整仓、跨平台或 GitHub Actions。实验类型化异步留在隔离开发。

### Foshan 第六批局部交付

按 §0，能力域估算 78／70／55／68／0，即 **总进度 53.81%，Windows 核心 73.91%，其余四平台本轮正式验收 0%**。整体基础契约仍为 1/25，不把异步隔离验证计成公开能力。

- [x] [相对文件的工程发现](openspec/changes/anchor-relative-source-project-discovery/verification.md)：从子目录用裸文件名、包根用嵌套路径或直接使用绝对路径，都发现同一最近工程和有效授权、依赖及锁。坏近端清单显式失败；无清单的独立源码保留旧行为。从 Windows 真实路径验证冷编译输入的指纹一致。
- [x] [进度条大计数边界](openspec/changes/saturate-cli-progress/verification.md)：增减先夹到 `[0,total]`，百分比和宽度按确切整数截断，不溢出；正常有效范围显示不变。VM 和原生 PE 都复验原 256 项矩阵与 9 项手写用例。
- Foshan 合批局部验收：工程发现 5 项、CLI VM 和默认 Win64 PE 各 265 项全部通过；两项规范严格检查通过，未新增 Wang 残留。不代表全量、跨平台或发布签收。
- [ ] 隔离分支的 Unit 用例已验证源码、冷归档、Win64 PE 各 100 次完成/取消竞争并每轮 Arc 回基线，三种名义终态另由实际 VM/PE 单项验证；未启用或推送该实验，下一批仍需迁移多种捕获、容量和失败闭包。

### Foshan 第七批局部交付

按 §0，能力域估算 78／71／56／68／0，即 **总进度 54.29%，Windows 核心 74.42%，其他四平台本轮正式验收 0%**。完整基础契约仍为 1/25，未将 B1 设计或隔离异步算作主线交付。

- [x] [库构建沿用所选模块策略](openspec/changes/preserve-library-build-profile/verification.md)：`build --mode lib --profile` 与 `check --profile` 按同一配置判定。未知或拒绝 profile 不产生包；默认专用构建行为及归档格式不变。
- [x] [RPC 回复预算和连接收尾](openspec/changes/bound-rpc-replies/verification.md)：显式受限调用可分别报告预算和提前结束；无效预算可以在发送前重试，读到超预算或不完整回复按测试范围收尾，重复关闭无害。保留旧 `call` 成功及既有报错语义，不延伸到原语直接抛出的所有 I/O 结果。
- Foshan 合批局部验收：构建模块策略 4 项，回环 RPC 源码 VM 和默认 Win64 PE 各 10 项，无失败或不支持；两项规范严格校验，无新增 Wang 残留。不执行被拒绝归档，不访问外部服务，未运行整仓、跨平台或 GitHub Actions。
- [ ] B1 多等待点仍在隔离树。需验证两个 PC 各自认证、同一 Task 可在不同站点观察、spill 与清理和真实冷归档；不改主线默认。

### Foshan 第八批局部交付

按 §0，能力域估算 79／71／57／69／0，即 **总进度 54.86%，Windows 核心 74.91%，其他四平台本轮正式验收 0%**。整体基础契约仍为 1/25；隔离 B1 不计为主线异步功能。

- [x] [语义查询采用已检查的枚举类型](openspec/changes/align-enum-symbol-type-identity/verification.md)：载荷枚举声明和签名引用采用同一类型键；保留符号身份、普通枚举和跨模块同名区分。
- [x] [秒表正确结算分段](openspec/changes/freeze-active-stopwatch-laps/verification.md)：新建/清零后读取为 0，停止时冻结未结算尾段，恢复时不把暂停纳入分段。不声称墙钟单调；旧停止态快照无法可靠恢复未结算尾段，迁移见文档。
- Foshan 合批局部：符号投影 3 项、实际 CLI JSON 对照、秒表 VM 和默认 Win64 PE 各 265 项全部通过；两个变更规范严格校验，自有进程无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] B1 双等待实验已在隔离环境验证真实源码、冷归档和默认 Win64 PE；保持默认关闭与旧读取器拒绝，B2/B3 尚未验收。本批不推送实验代码。

### Foshan 第九批局部交付

按 §0，能力域估算 79／71／58／70／0，即 **总进度 55.21%，Windows 核心 74.91%，其他四平台本轮正式验收 0%**。完整基础契约仍为 1/25；隔离异步实验不计作主线能力。

- [x] [无工作区时保留显式目标](openspec/changes/preserve-no-workspace-command-target/verification.md)：check/build/test 带 --all 时不再把显式源文件或测试子目录换成包根。无工作区但希望覆盖整包，应显式传包目录；有工作区时继续按成员运行。
- [x] [带步幅的字节行复制](openspec/changes/copy-strided-byte-rows/verification.md)：纯 Wang API 在写入前验证两端完整范围；同缓冲重叠也遵循原始源数据，保持填充/其他字节不变，无整图临时分配。零尺寸与失败可重试，现支持非负步幅。
- 同一 Windows 合批：工作区 5 项，binary 源码 VM 与默认 Win64 PE 各 16 项，图集示例 VM/PE 输出一致，两项变更规范严格校验，无新增自有 Wang 残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] B2 在隔离树通过两份三等待点夹具的源码 VM、冷包和实际 Win64 PE，Win64 三个独立等待点为 4→3→2 个线程，关闭态和旧 ABI3 重检对照仍拒绝。实验仍默认关闭，未推送，不代表正式 P01 已验收。

### Foshan 第十批局部交付

按 §0，能力域估算 79／71／59／71／0，即 **总进度 55.56%，Windows 核心 74.91%，其他四平台本轮正式验收 0%**。完整基础契约仍为 1/25。只计主线交付，未将隔离异步计入。

- [x] [命名载荷匹配的局部重命名](openspec/changes/index-checked-named-match-bindings/verification.md)：在同一可检查的无导入文档内，声明、守卫和结果处都索引到各自分支的绑定；同名其他分支、构造器和弃元不误改。实际 CLI 的 UTF-16 位置对照通过，不声称跨模块。
- [x] [YAML 文档起始 BOM](openspec/changes/recognize-initial-yaml-bom/verification.md)：两个解析入口都识别绝对开头单个 BOM，键名不会含文档标记，重复键不再漏检；预算与后续位置原数据保留。
- 同一 Windows 局部组：编辑器 10 项和一次实际 CLI；YAML VM／Win64 PE 各 13 项，原订单消费者各 5 项；两项变更规范严格校验，无新增自有 Wang 残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] B3 八等待点/十二保存槽在隔离环境通过源码、冷包和 Win64 PE；第九站与第十三槽拒绝，默认和旧读取器仍拒绝实验包。未启用、未推送。
- [ ] P01 C1 的作用域交接仍在隔离开发。根 VM 错误后会等待现有任务；若某普通任务等待仅由错误后路径触发的解锁，可能无法退出。按根调用归属取消并排空的 Windows 验收未关闭；不以外部测试期限代替运行时清理。

### Foshan 第十一批局部交付

按 §0，能力域估算 79／72／60／71／0，即 **总进度 56.04%，Windows 核心 75.42%，其他四平台本轮正式验收 0%**。完整基础契约仍为 1/25；隔离异步和待实施设计不计进度。

- [x] [热重载保留只读集合的共享身份](openspec/changes/preserve-hot-readonly-collection-aliases/verification.md)：只读视图和底层可变容器在候选内仍共享一个存储对象，不改可写权限；原本独立的容器不合并，拒绝的候选不污染旧代。原来的实际 watch 行为 1/1 → 2/1，候选通过同一复现 1/1 → 2/2。
- [x] [确定性 RGBA8 PNG 导出](openspec/changes/encode-stored-rgba8-png/verification.md)：纯 Wang 模块，分配前核对像素区域、步幅与字节预算。未压缩存储块、固定顺序，无额外整帧副本；只导出，不处理解码、色彩转换或压缩优化。同名外部依赖键需要改名。
- Windows 合批局部：热迁移 4 项、登记 2 项、PNG VM 和 Win64 PE 各 6 项，实际图集示例二进制摘要一致。独立分车道还核对了冷包、CRC/Adler 和跨块边界。三项变更严格校验，自有 Wang 无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] C1 作用域转交通道单次交付 100 轮各通过源码 VM、无松散源码的冷包和实际 Win64 PE；保留默认关闭与旧版拒绝，未推送实验代码。C2 另验先绑定再发送和真实取消令牌。
- [ ] [根任务失败时按归属排空](openspec/changes/quiesce-failed-root-invocations/tasks.md) 仅新增待实施方案；VM、可恢复原生测试、计时器和宿主的独立门禁尚未完成。

### Foshan 第十二批局部交付

按 §0，能力域估算 79／72／61／72／0，即 **总进度 56.39%，Windows 核心 75.42%，其他四平台正式验收 0%**。基础契约仍 1/25；不把隔离原型计入主线。

- [x] [二进制半精度交换](openspec/changes/exchange-binary16-fields/verification.md)：纯 Wang 提供 binary16 与 float32 的显式大小端转换，最近偶数舍入并处理次正规数、符号零、溢出和规范 NaN，写入失败不改动缓冲。独立参考覆盖 65,536 个编码和 1,116 个代表性舍入输入。
- [x] [避免归档依赖路径冲突](openspec/changes/avoid-archive-dependency-path-collisions/verification.md)：自动分配外部包目录时先保留本地目录。真实应用源运行和只有归档的冷运行都输出 42；原有 ABI 2 和重复键拒绝保留。
- 同一 Windows 候选通过归档 Rust 3 项、半精度 VM 和 Win64 原生各 8 项，实际半精度顶点包两端同字节；两项规范严格校验，无新增自有 Wang 进程残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] 根错误后普通 VM 子任务收尾仅在隔离原型通过五项定向测试；默认关闭。计时器、续体、宿主重入和原生恢复路径尚未签收。
- [ ] C2 作用域交接仍隔离。暂未通过源程序正例门禁，不能合入或宣称可用。

### Foshan 第十三批局部交付

按 §0，能力域估算 80／72／62／72／0，即 **总进度 56.86%，Windows 核心 75.91%，其他四平台正式验收 0%**。基础契约仍 1/25，不把隔离实验计入主线。

- [x] [模块权限按已解析的目标检查](openspec/changes/align-checked-builtin-admission/verification.md)：源码检查、VM 和冷包准入使用同一内建能力集合，不因同名用户函数误判；不改默认开放语义和 ABI 2。拒绝条件只验准入，不执行；明确允许的实际程序源码和冷包都输出 42。
- [x] [纯 Wang MINSTD 可回放流](openspec/changes/replay-minstd-streams/verification.md)：显式种子、跳步、有界拒绝采样，失败不提交状态。独立参考核对 512 种初始状态。仅用于可重现的非安全序列，不替代通用或安全随机。标量 step/advance 有效应证明；抽样接口不承诺零分配。
- 同一 Windows 候选：权限 31 项、内置包注册 2 项、回放库 VM 和 Win64 PE 各 6 项，实际回放示例两端输出一致；两项 OpenSpec 严格通过。自有 Wang 无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] C2 的三种作用域模式在隔离树通过源码、冷包和 Win64 PE，保留关闭态和旧读者拒绝；未推送或启用，原 scope 完整迁移仍未完成。
- [ ] 普通 VM 根错误隔离原型追加计时器收尾：本机定向用例和实际 CLI 已通过，默认仍关闭；续体内部计时器、宿主重入、原生恢复路径等仍待验证。

### Foshan 第十四批局部交付

按 §0，能力域估算 80／72／63／73／0，即 **总进度 57.21%，Windows 核心 75.91%，其他四平台正式验收 0%**。基础契约仍 1/25，不计隔离原型。

- [x] [VM 重打包替换旧负载](openspec/changes/replace-vm-bundle-payload/verification.md)：剥离已识别的历史负载，再写入新的。实际直接打包与以旧成品为 runtime 重打均为 32,064,313 字节、SHA-256 相同，旧内容标记消失。损坏输入先拒绝，不替换原输出；未执行生成物。
- [x] [纯 Wang 整数 2D 命中](openspec/changes/classify-int32-hit-regions/verification.md)：在同一 SoA 表上支持全 int32 方向、闭线段相交和有限预算的多边形点选。边界优先，内部采用奇偶规则；独立参考 1,088 个判定一致。扫描不逐顶点分配，不承诺零分配。
- 同一 Windows 候选：重打包 11 项、注册 2 项、几何 VM 和 Win64 PE 各 7 项，实际地图示例两端分别输出内部、边界、缺口。两项 OpenSpec 严格通过、自有 Wang 无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] C2b 的 Ready 路径一次性启动嵌套叶任务：实际源码 VM、无源码冷包及 Win64 PE 已通过，隔离且默认关闭；原 scope 的多观察者失败与祖先环未迁移。
- [ ] 根错误后旧续体及其内部计时器的归属原型本机定向测试已通过；未合入或启用默认，其他根入口和原生恢复路径仍未签收。

### Foshan 第十五批局部交付

按 §0，能力域估算 80／72／64／74／0，即 **总进度 57.56%，Windows 核心 75.91%，其他四平台正式验收 0%**。完整基础契约仍是 1/25，不含隔离实验。

- [x] [构建清单按已检查的源码模块计数](openspec/changes/count-checked-source-modules/verification.md)：三个实际项目准确记录 1／1／3，存在合法空锁文件不改变归档与清单字节。保留字段名与 ABI；不是监控文件数，也不是裁剪后代码段数。
- [x] [纯 Wang 的有界 PCM16 WAV](openspec/changes/exchange-bounded-pcm16-wave/verification.md)：可检查单/双声道小端 PCM16 的有效数据窗口，以及在字节预算内导出；不播放，不声称支持压缩或可扩展 Wave 格式。截取右声道示例在 VM 和真实 Win64 PE 均产生同一 48 字节，另经冷包和独立 Python 参考对照。
- 同一 Windows 候选通过清单 6 项、包注册 2 项、WAV VM 和 PE 各 8 项；两项规范严格通过，没有新增自有 Wang 残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] 根错误清理的顶层命名宿主入口 H1 仍默认关闭。原型定向通过，不等同 HTTP 独立请求域，也未合入产品。
- [ ] C2c 的两个观察句柄按序发布、叶错误聚合和独立兄弟收尾仍在隔离开发；不能宣称完整 scope 已迁移。

### Foshan 第十六批局部交付

按 §0，能力域估算 80／72／65／75／0，即 **总进度 57.91%，Windows 核心 75.91%，其他四平台正式验收 0%**。基础契约仍 1/25，不将隔离实验计作主线。

- [x] [多成员构建默认分别保存库](openspec/changes/isolate-implicit-workspace-libraries/verification.md)：同名包默认输出到各成员自己的 build 目录；目录冲突在钩子和写入之前拒绝。实际两份归档及清单各与显式目录输出逐字节一致，没有覆盖或运行生成物。
- [x] [纯 Wang CRC32 与 CRC32C 局部提速](openspec/changes/accelerate-checksum-windows/verification.md)：校验值、增量写入、合并和 PNG 字节保持不变。旧版相同编译器的 Foshan x64 PE 暖身交错对照中，两种 CRC 的中位耗时约从 51.5 ms 降至 31 ms，固定 PNG 用例从 61.3 ms 降至 38.9 ms；只代表这批本机输入和配置。
- 同一 Windows 局部组：工作区 7 项，checksum 与 PNG 的 VM 和 Win64 PE 各 6 项，实际图集产物保留历史字节摘要；两项 OpenSpec 严格通过，无新增自有 Wang 残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] C2c 双观察者、单一预期错误与独立兄弟收尾在隔离环境三条 Windows 路径已通过；实验仍关闭，C3 祖先环尚需联合验收。
- [ ] 同一 VM 的 H2 请求域仅在隔离原型通过合成测试；默认关闭，未开网络端口，未验证原生测试路径。

### Foshan 第十七批局部稳定版

按 §0，能力域估算 80／72／66／76／0，即 **总进度 58.26%，Windows 核心 75.91%，其他四平台正式验收 0%**。完整基础契约仍为 1/25；未把隔离原型计入主线。

- [x] [原生测试结果独立成行](openspec/changes/frame-native-test-result-lines/verification.md)：`Io.Print` 不换行也不吞测试结果。底层测试专用帧分隔输出和状态；CLI 成功核验后才移除分隔，保留用户空行并兼容原有裸状态行。合并候选解析 2 项、真实 Win64 集成 4 项通过，覆盖未换行输出和失败后继续。
- [x] [纯 Wang 定时器查询不分配快照](openspec/changes/avoid-timer-poll-snapshots/verification.md)：保留原有快照 API，空／非空队列尚未到期时直接读标量堆顶。配对原生探针的 16,384 次查询额外分配从 49,152 次、2,752,512 字节降至零。合并后用内置导入检查 heap、timer、房间和帧预算，VM 和自链接 Win64 各 15 项通过；实际房间样例输出与 README 字节一致。
- 同一 Windows 候选 `b7f49e1`：局部规范严格通过；私有作业退出，无新增 Wang 进程残留。不含整仓、跨平台、GitHub Actions 或发行。
- [ ] C3 真实非祖先 Ready 后同步观察直接祖先，实际源码、冷包和 Win64 输出 `ancestor join delivered false`；类型化循环等待在安装／登记前拒绝。隔离开关仍关闭；完整 scope 组合与 D1 尚未签收。
- [ ] Win64 原生失败恢复 N1 的私有 C 探针已退出并回收票据，但实际生成的 Wang 测试入口、链接子任务和 Arc 尚未验收。

### Foshan 第十八批局部稳定版

按 §0，能力域估算 80／73／67／77／0，即 **总进度 58.84%，Windows 核心 76.42%，其他四平台正式验收 0%**。完整基础契约仍为 1/25；未把隔离原型计入主线。

- [x] [热更新句柄载荷预检](openspec/changes/validate-hot-handle-payload-types/tasks.md)：已进入复用路径的 Rc／Arc／Weak 只复用同一受检载荷类型。发现已检查类型变化时，在初始化和切代前拒绝，继续沿用旧句柄及旧路由。Foshan 两个定向用例加一个既有活 Arc 控制；没有执行不兼容候选。不声明已解决跨代同名名义布局或 Arena／ArenaRef 状态。
- [x] [纯 Wang 二进制分块拷贝](openspec/changes/move-unaligned-buffer-blocks/verification.md)：保留全部范围先验证、非对齐与重叠方向，完整 16 字节一组。Foshan 等输入配对原生：24 次 256 KiB 非对齐拷贝中位约 52.1→1.2 ms，实际 WAV 探针约 54.7→2.3 ms；不是小块优化，15 字节原生探针约慢 6.9%，样本区间重叠，探针 PE 增 1,024 字节。
- 同一 Windows 候选 `c70083d` 以内置导入跑 binary 19 项、WAV 8 项，VM 和自链接 Win64 各通过。PNG／语音切片／库存帧三个示例的新 VM 与 PE 字节与旧 VM 一致；相关规范严格通过，私有作业无残留。未跑整仓、跨平台或 GitHub Actions。
- [ ] 异步 D1 两个原始分支夹具完成隔离迁移验收（进度 13/29 只计隔离）：条件／臂失败不汇合，真假臂实际 Win64 线程各为 5→4→3；源码、冷包、同源关闭控制通过。D2 作用域竞态、完整 scope 仍待验，未开启默认。
- [ ] 原生 N2a 实际生成测试入口的六项失败、恢复与截止场景在私有 Win64 通过；关联父子、Arc 及计时器不在该收据，未发布。

### Foshan 第十九批局部稳定版

按 §0，能力域估算 80／73／68／78／0，即 **总进度 59.19%，Windows 核心 76.42%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [纯 Wang cron 周日及步长边界](openspec/changes/expand-weekday-sunday-alias/verification.md)：显式星期字段支持 `7` 作为周日，`0` 与 `SUN` 同值去重；区间和步长先按原值展开，通配域不扩大，超大步长不过界。旧版 Foshan VM 和 Win64 都拒绝 `7`，新内置导入的 VM 与自链接 Win64 各通过 9 项。
- [x] 日历示例实际源码、无松散源的冷包和自链接 Win64 输出字节一致；独立公历参考 600 个结果一致。未跑整仓、跨平台或 GitHub Actions。
- [ ] 完整作用域 C4 已在隔离 Windows 的源码、冷包及 PE 核对原输出；另外用同一 fixture 的真实叶任务队列项验证 VM 主函数确实在叶仍挂起时返回，后来收尾为零。该独立证据不等于在 PE 中直接测出返回瞬间，或已发布实验能力。当前异步 14/29 仅指逐份隔离验证，D2 和合并验收仍未完成。

### Foshan 第二十批局部稳定版

按 §0，能力域估算 80／73／69／79／0，即 **总进度 59.54%，Windows 核心 76.42%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [终端标签文字与填充宽度](openspec/changes/measure-cli-control-labels/verification.md)：`cli.strip_ansi` 识别本库生成的完整光标、样式和 OSC 8 链接标记，不吞标签文字或把链接地址当文字。未知或不完整序列保留；不是安全净化器，也不是东亚终端列宽计算。填充只算一次差值，并拒绝无法表示的长度。
- [x] 内置 CLI 标准库的 Windows VM／原生各 14 项通过；原例源码、无松散源冷包、自链接 PE 输出字节一致。精确候选 `bd9a5ce`，仅跑局部验证，未跑整仓、其他平台或 GitHub Actions。
- [ ] C4 和 D2 的两份独立入口已在同一隔离二进制中通过 VM、冷包与 Win64；两包字节与分别验收时相同。D3 多重选择还在联合验收；试验保持默认关闭。

### Foshan 第二十一批局部稳定版

按 §0，能力域估算 81／73／70／80／0，即 **总进度 60.11%，Windows 核心 76.91%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [普通库构建失败保留上一份归档](openspec/changes/publish-library-report-before-archive/verification.md)：先锁定并写好必需报告，最后发布归档。Foshan 的 `build-lib` 与 `build --mode lib` 都实测报告被占用时返回错误、旧归档与报告均不变、不报成功；释放锁后重试成功。保留首错、清暂存，旧／新报告均限 16 MiB。不承诺断电或并发读取下双文件快照原子性。
- [x] [检查器保留局部 Arena 别名的同一生命周期](openspec/changes/track-direct-local-arena-aliases/tasks.md)：直接绑定 `Arena` 或 `ArenaRef` 的同型局部标识符后，原帧结束仍可被检查器识别。定向 Rust 组 7 项；健康别名在源码 VM 与冷包通过，既有正常无别名 Win64 PE 通过。Win64 对健康别名仍给出明确不支持诊断，不是原生功能落地。
- 同一 Windows 候选 `0b54009`：普通归档回滚／锁／上限定向 Rust 共 5 项，两条真实入口各做成功、失败、重试，不执行这些验证归档。相关规范严格通过，无新增残留进程。未运行整仓、其他平台或 GitHub Actions。
- [ ] 双重选择 D3 两个原 fixture 已通过源码、冷包、Win64 隔离，两个原生门控出口均按 5→4→3→2 个线程退出。仅隔离验收 17/29，不等于默认功能。

### Foshan 第二十二批局部稳定版

按 §0，能力域估算 81／73／71／81／0，即 **总进度 60.46%，Windows 核心 76.91%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [纯 Wang 配置保留非 ASCII 空白](openspec/changes/preserve-config-scalar-spaces/verification.md)：`yamlconfig` 只把 ASCII 空格和 Tab 当作此处的格式分隔，保留键和值内的 Unicode 字面字符。带此类空白的普通文本不会再被误判为布尔或数字。依赖旧版自动裁边的配置需显式移除不想保留的字符。
- [x] 同一 Windows 候选 `c627a23` 的配置和订单用例在 VM／Win64 各通过 17＋5 项。健康示例的 VM、冷包和自链接 PE 输出字节一致。两个规范严格通过；关闭的沙箱路径没有放宽，未运行整仓、其他平台或 GitHub Actions。
- [ ] D4 嵌套选择隔离构建和定向验收进行中；尚未开启默认能力。

### Foshan 第二十三批局部稳定版

按 §0，能力域估算 81／74／72／82／0，即 **总进度 61.04%，Windows 核心 77.42%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [Win64 普通任务使用统一受检调用计划](openspec/changes/unify-win64-task-invocation-ownership/tasks.md)：静态确认目标、参数顺序和现有 Arc 使用方式；合法但尚无法精确刻画的宽度转换保留原有发射路径。Windows 计划检查 3 项，三个 VM／默认 Win64 原生兼容用例通过；本轮没有改变默认 ABI、运行时或释放行为，不算完成交接协议。
- [x] [ISO 日期解析拒绝无效输入](openspec/changes/validate-iso-calendar-fields/verification.md)：非法日期、时分秒、偏移和尾随文本不再悄悄变成另一个时间；合法格式和毫秒截断保持。Windows 默认候选内置日期用例 VM／PE 各 10 项，使用样例各 1 项；288 个独立参考结果一致，原示例 VM、冷包和原生字节相同。
- 同一 Windows 候选 `e920693`，范围内规范严格通过、未新增残留进程。未运行整仓、其他平台或 GitHub Actions。
- [ ] 嵌套选择 D4 已通过三种 Windows 隔离入口；待验有界循环。统一任务所有权的运行时交接、调用域、计时器、续体及默认切换仍未完成。

### Foshan 第二十四批局部稳定版

按 §0，能力域估算 81／75／73／83／0，即 **总进度 61.62%，Windows 核心 77.93%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [源码监视按实际读到的版本判断重试](openspec/changes/bind-source-watch-to-consumed-inputs/tasks.md)：编译失败时不会把未用于本次编译的预扫描版本错误记为“已处理”；本地已授权依赖清单也按加载器实际读到的字节记录。Windows 定向 10 项（新增 4 项及现有 6 项控制）。这轮不重新加载根 Project 清单，不扩大依赖授权。
- [x] [分帧读写支持固定缓冲的显式窗口](openspec/changes/bound-framing-input-windows/verification.md)：只消费指定来源段，非法窗口不污染新接口状态；原地编码先移动载荷再写短头，保留旧接口行为，不声称零拷贝。462 组独立快照对照；同一 Windows 候选 VM 与自链接 PE 各 14 项，库存示例 VM、冷包、PE 输出字节一致。
- 同一候选 `7025125`，局部规范严格通过；有界作业无新增残留。未运行整仓、其他平台或 GitHub Actions。
- [ ] D5a 有界计数和守卫提前退出已在源码、冷包及原生隔离通过（21/29 逐份夹具）；只读根状态为此证据边界。D5b 可写累加器和正式默认能力仍待验。

### Foshan 第二十五批局部稳定版

按 §0，能力域估算 81／76／74／84／0，即 **总进度 62.20%，Windows 核心 78.44%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [根清单热更新用发现时的实际字节](openspec/changes/capture-root-manifest-during-source-discovery/tasks.md)：编辑器快速二次保存不会再让监听错把没有编译的版本标成已处理。目录项目按有效入口重新发现；显式文件入口固定；失败保留旧程序，清单、依赖或插件的权限没有放宽。Windows 来源监视定向 16 项，其中 6 项为根清单对照。
- [x] [纯 Wang 带洞及多轮廓点选](openspec/changes/classify-compound-hit-regions/verification.md)：`hit2d.locate_rings` 按每个环分别闭合、奇偶规则和边界优先分类，不在轮廓之间造边。保留原 `locate`，不承诺多边形拓扑并集。独立整数参考 3,253 点一致；同一 Windows 候选 VM／PE 各 12 项，原示例源码、冷包与原生输出一致。
- 精确候选 `4544dd0`，局部规范严格通过，无新增残留。未运行整仓、其他平台或 GitHub Actions。
- [ ] D5b 唯一写回位置的计数、取消和除零回滚已通过源码、冷包和 Win64 隔离验收（23/29）；交替目标、默认异步及正式任务所有权交接尚待验。

### Foshan 第二十六批局部稳定版

按 §0，能力域估算 81／77／75／85／0，即 **总进度 62.78%，Windows 核心 78.96%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [C 宿主同时读取的字符串保持有效](openspec/changes/preserve-simultaneous-embed-strings/tasks.md)：迭代返回的字符串键和值不互相覆盖；回调接收多个字符串时，所有参数在该次调用期间保持有效，返回值在借用结束前复制。保持原 C ABI；Windows Rust 公共接口用例 3 项并用 MSVC 编译独立 C 宿主，实际 DLL 输出 `embed string lifetime: ok`。不声明旧无效引用可安全读取。
- [x] [纯 Wang UTF-8 ↔ UTF-16LE/BE 严格转码](openspec/changes/transcode-utf16-byte-fields/verification.md)：显式端序与字节窗口，完整检查和预算预检在输出分配前完成；保留 NUL 与 BOM，拒绝无效编码并报告字节偏移。不改旧 API 或指针接口。Windows VM／Win64 各 10 项，独立对照覆盖 22 组有效字段和 38 个拒绝方向，原示例源码、冷包和原生字节相同。
- 默认 CLI 候选 `c319b9a`，独立健康 C 宿主使用相同 FFI 源 `224a262` 的 DLL；相关规范严格通过。未运行整仓、其他平台、GitHub Actions。
- [ ] D5c1 交替等待仍在联合验证。W2 每次调用的私有所有权包通过 11 个真实 Win64 场景，但尚未默认启用；W3 每例域、定时器和续体仍未合并。

### Foshan 第二十七批局部稳定版

按 §0，能力域估算 82／77／76／86／0，即 **总进度 63.35%，Windows 核心 79.44%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [C 宿主先检查标量参数再调用](openspec/changes/validate-embed-scalar-calls/tasks.md)：按已检查签名验证实参数量、标量类别及范围，`float32` 按单精度落位。错配在运行用户函数或回调前返回错误，保留现有输出和句柄。Windows Rust 用例 4 项，同源 DLL 对独立 MSVC C 宿主通过；ABI 版本未变，依赖旧错参宽容的调用方需按签名传参。
- [x] [SoA 按行索引做稳定排序](openspec/changes/order-soa-row-indices/verification.md)：只写调用者指定目标列的有效窗口，不挪动实体其他数据；平键无论升序或降序都按原行号。Windows VM 与 PE 各 11 项；128 个独立参考表、1,512 个索引吻合，原粒子示例源码、冷包和原生字节一致。不承诺帧时间或零分配。
- 默认 CLI 候选 `d9855ba`，独立 C 宿主来自同一修复 `7bca836` 的实际 DLL。相关规范严格通过，未跑整仓、其他平台或 GitHub Actions。
- [ ] D5c1 独立交替等待已通过三个 Windows 入口。兼有父任务继承的固定调度仍需单独验收；私有试验未默认开启。

### Foshan 第二十八批局部稳定版

按 §0，能力域估算 82／78／76／87／0，即 **总进度 63.68%，Windows 核心 79.96%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。

- [x] [C 宿主可只读预检记录模式](openspec/changes/preflight-embed-record-readers/tasks.md)：在导入前比较已加载写者和读者的受检声明，报告新读者所需的缺失字段；适用于同一或两个存活引擎，不改已有演进、导入或权限行为，不验证任意存档二进制，也不自动迁移。Windows Rust 4 项及匹配 DLL 的独立 C 宿主通过。
- [x] [粒子回放逐帧核对完整位置与速度](openspec/changes/verify-particle-replay-state/verification.md)：每轮 10,000 帧检查 320,000 个状态值，原输出不变。原加权和漏掉的相互抵消位移与末帧速度偏差，在私有 VM／Win64 对照中都能定位到第一处。默认／相位 2 与独立参考逐字节一致，根进程再验证相位 2 的源码、冷包与真 Win64 PE。
- 候选 `5c3e0fe`，同源存档预检 DLL `fc8a87d`，相关规范严格通过。未跑整仓、其他平台或 GitHub Actions，不能以粒子样例替代全语言确定性。
- [ ] 具有父任务的固定调度等待已通过源码、冷包与 Win64 隔离验证，共 25/29 旧夹具逐份验过。外置及局部计时器迁移、默认异步和发布门仍待完成。

### Foshan 第二十九批局部稳定版

按 §0，能力域估算 82／78.5／76.5／87／0，即 **总进度 63.92%，Windows 核心 80.21%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。运行时和 Wang 库各上调 0.5 个百分点，未给其他平台或正式发行门禁计分。

- [x] [热更时新增普通枚举字段](openspec/changes/initialize-hot-enum-members/verification.md)：未标记 class 可用 `@default(member = "Ready")` 选定字段所属枚举的成员。旧实例保留别名和已生效的值；改名、重编码或换归属不能用默认值绕过。Windows VM 定向 3 项，覆盖 5 次成功切换与 14 次拒绝后继续使用旧程序。不改变存档或标记类型的规则。
- [x] [纯 Wang 随机流回退与重放](openspec/changes/rewind-minstd-streams/verification.md)：`minstd.rewind` 按实际消耗的原始步数回退，不是撤销游戏事件。普通 `import minstd;` 在集成 CLI 下通过 VM／原生各 10 项；示例和独立 1,024 行参考在源码 VM、隔离冷包和真 Win64 PE 下分别逐字节一致。
- 集成源码 `f670e8f`，枚举用例在同源 VM `1928cdb` 上验证，未重复跑。两项变更及对应规范严格验证；13 个集成作业正常退出且无活动子进程。未跑整仓、其他平台或 GitHub Actions。
- [ ] 带载荷枚举迁移、用户自定义迁移钩子、在途异步帧和旧代回收仍需独立证明；本批不改变默认异步状态。

### Foshan 第三十批局部稳定版

按 §0，能力域估算 82／78.5／77.1／87／0，即 **总进度 64.07%，Windows 核心 80.21%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅库与工具域上调 0.6 个百分点，加权后增加 0.15 个百分点。

- [x] [格式化不改变插值中跨行字符串的值](openspec/changes/preserve-interpolated-literal-spans/verification.md)：用词法器的原始字节范围保护嵌套普通串、原始串与字节串，闭合后的代码仍参与缩进。格式矩阵 280/280；原先将空格移到下一行的合法样本在两次格式化前后输出逐字节不变，`--check` 从 1 变为 0，坏串拒绝写入。
- [x] [纯 Wang 增量 UTF-8 解码与 CSV 联用](openspec/changes/decode-strict-utf8-windows/verification.md)：`utf8.decoder()` 可从原始字节窗口拼完跨块字符，非法或末尾截断时保留首错位置。内置模块普通导入 VM／原生各 8 项；219 个切分结果在源码 VM、隔离冷包和真 Win64 PE 上与独立参考逐字节一致。
- 集成源码 `a654bbe`，两项变更及对应规范严格通过。17 个集成作业按预期退出，无活动子进程。未跑整仓、其他平台或 GitHub Actions。
- [ ] 编辑器实际插件联调、文件流端到端输入与内存上界另行验收。本批没有改默认异步状态或关闭平台门禁。

### Foshan 第三十一批局部稳定版

按 §0，能力域估算 82／79.1／77.1／87／0，即 **总进度 64.21%，Windows 核心 80.52%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅 Windows 运行时上调 0.6 个百分点，加权增加 0.138 个百分点；既有接口、测试和构建检查不重复计分。

- [x] [Windows 原生文本与原始字节分流](openspec/changes/verify-text-byte-ingress/verification.md)：整文件读文本拒绝非法 UTF-8，分块读按每次读取独立替换，读原始字节不改值。十六进制两种解码入口不再静默跳过坏数据，解码到文本和返回原始字节遵守各自规则。实际 `wang test` 的 VM／原生各 5 项通过；源码、独立冷包、真 Win64 PE 输出逐字节一致。同一 PE 和新冷包分别正确拒绝 15 个异常编码。
- [x] **Windows x64 更新时先重建运行时。** `wang_hex_decode` 已从 FS 移到 types。拉取后先执行 `pwsh -NoProfile -File scripts/build-aot-runtime.ps1`，成功后再构建 CLI 与目标 PE。构建前检查用链接器的同一选择规则；六组隔离回放验证标准对象优先、缺伴件警告、混配及错误对象拒绝。只覆盖本次符号归属与对象格式，不保证同 ABI 的所有旧缓存都能被发现。
- 集成源码 `a2ed03c`，一项变更及三份规范严格通过。46 个集成作业按预期退出，无活动子进程。未跑整仓、其他平台或 GitHub Actions。
- [ ] OS 路径与参数编码、原始 ByteBuf 打开或读取失败、资源耗尽仍需单独验收。没有关闭整个字符串契约，也没有切换默认异步。

### Foshan 第三十二批局部稳定版

按 §0，能力域估算 82／79.1／77.1／87.5／0，即 **总进度 64.26%，Windows 核心 80.52%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅 Windows 可复现门禁与交付流程上调 0.5 个百分点，加权增加 0.05 个百分点。

- [x] [Windows x64 原生测试按文件监管进程树](openspec/changes/own-win64-native-test-processes/verification.md)：`wang test --native` 默认在创建时分配独立 Job，不设执行时限。可选 `--native-timeout-ms 1500` 只给每个已构建的测试 PE 计时，不包含排队、编译或项目钩子。超时只回收本文件的 Job，保留原始首错，文件报错而不把部分输出计作已通过或失败的用例；其余文件继续。
- 集成源码 `66d9cf0`，沿用第三十一批同源四枚对象。两项真实 CLI 验证通过：无时限正常执行并核对双路输出；显式超时回收已确认运行的子进程，独立同名进程和健康测试文件正常结束。外层限时保护未触发，活动进程归零。未重复计算隔离回归；未跑整仓、其他平台或 GitHub Actions。
- [ ] 逐用例可信回执、进程内任务所有权与内存收尾仍需独立验证。本批不接管未归属的用户程序，不改变默认异步。

### Foshan 第三十三批局部稳定版

按 §0，能力域估算 82／79.9／77.1／87.8／0，即 **总进度 64.47%，Windows 核心 80.93%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。运行时上调 0.8 个百分点，Windows 构建门禁上调 0.3 个百分点，加权增加 0.214 个百分点。

- [x] [Windows 进程参数与当前目录显示](openspec/changes/fix-win64-process-text-ingress/verification.md)：同一夹具以源码、移走源码后的 ABI 2 包及真实 Win64 PE 验证 Unicode、空参数、引号和跨旧截断边界的长参数。只有已确认导入宽字符接口的新 PE 执行四个非法 UTF-16 拒绝对照。没有改变文件系统授权。
- [x] **Arena 结束时释放槽数组。** [VM](openspec/changes/release-ended-vm-arena-storage/verification.md) 实际分配 100,000 个槽，有别名留存时容量仍从 131,072 降到 0；[Win64 独立探针](openspec/changes/return-win64-arena-slots/verification.md) 统计槽数组成功分配和归还均为 1,029 次，256 轮后存活 0。真实整数夹具的源码、隔离冷包与 Win64 PE 输出一致。这不是 RSS 或整个堆的回收证明。
- [x] [生成的 Windows types 对象与本地输入绑定](openspec/changes/bind-win64-types-inputs/verification.md)。已有同版 FS、sync、log 时执行 `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly`，再编译 CLI 和目标程序。缺少其他对象或切回旧协议时按对应版本完整重建。只校验这一条生成链的源码标识，不保证工具链或其他缓存的新旧。
- 集成源码 `1d1b212`。三组定向测试 6＋1＋7 项、单独 VM 容量用例、三例冒烟及四项变更与三份规范通过。19 个集成作业和 7 个规范作业均按预期退出。未跑整仓、其他平台或 GitHub Actions。
- [ ] 目录变更竞态、特殊路径、OS 其他文字接口、跨任务与复杂引用的生命周期、长稳内存和其余平台分别验收。本批不改变默认异步。

### Foshan 第三十四批局部稳定版

按 §0，能力域估算 82／80.4／77.1／87.8／0，即 **总进度 64.59%，Windows 核心 81.18%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.5 个百分点，加权增加 0.115 个百分点。

- [x] [C04：保留式热更的文件与进程操作](openspec/changes/gate-staged-hot-file-effects/verification.md)。已有程序时，候选初始化实际触达受限操作即拒绝，不再让它先改变文件或进入共享文件注册表。旧程序、热值和模块策略继续有效。把这些操作移到提交后的入口；首装和显式冷装载不变。[具体范围与例外](docs/hot-reload.md)。
- 源码 `fcf66e9`。VM 源码安全点及宿主对照 5 项，Rust 链接的公开嵌入 C ABI 归档测试 1 项，静态分类 1 项。首轮包装器清退异常及两份原测试程序的直接验收分别记录，未重复编译该组。
- [ ] 本批未跑独立 DLL、实际 CLI 文件监听或跨平台回归，不代表整个文件系统、进程或外部 I/O 可回滚。其余外部副作用和在途资源仍需逐域验证。

### Foshan 第三十五批局部稳定版

按 §0，能力域估算 82／80.8／77.1／87.8／0，即 **总进度 64.68%，Windows 核心 81.39%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.4 个百分点，加权增加 0.092 个百分点。

- [x] [C03：官方 C# 包装器的 ABI 准入与回调生命周期](openspec/changes/guard-managed-embed-callbacks/verification.md)。创建前核对 ABI v1；每个引擎按原名保留当前委托，替换成功后才释放旧引用。诊断注销与引擎关闭不再让包装器长期保留已退役的目标。宿主仍须单线程串行访问同一实例，禁止重入或通过裸句柄抢改绑定。
- 源码 `2ebe6ae`。Windows x64 实际 DLL 双引擎、64 次同名替换、5 次整数回调、2 次诊断及清空后静默均通过。确认 67 个已注册函数目标、3 个诊断目标在退役后回收；另 4 个未注册的无效名目标未被持有。不兼容版本对照拒绝且初始化计数为 0。两项规范校验严格通过。
- [ ] 未关闭 C03。失败注册的状态切换仅验证托管分支，未验证动态库卸载、Unity/IL2CPP、其他运行时或平台；未跑整仓或 GitHub Actions。

### Foshan 第三十六批局部稳定版

按 §0，能力域估算 82／80.8／77.6／87.8／0，即 **总进度 64.80%，Windows 核心 81.39%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅库与工具领域上调 0.5 个百分点，加权增加 0.125 个百分点。

- [x] [F04：单个直接 Git 依赖的显式更新与离线复用](openspec/changes/refresh-exact-git-dependency-ref/verification.md)。`wang get --update` 从来源精确选分支、标签或远端默认 HEAD，检出后核对提交。热、冷缓存更新同一分支生成相同锁；普通 `wang get` 可离线保留已安装的固定提交。同名已锁标签改指、分支缺失和非法引用均拒绝，旧锁逐字节不变。要改用新标签，先修改清单再显式更新。
- 源码 `859cf40`。Windows x64 自有本地 Git 源，14 次成功解析各有实际 Wang 消费者验证，另 4 次预期拒绝。单项 Cargo 测试通过，但首次外层 Job 未自然清空，已仅清退该 Job；同一测试程序直接隔离复验通过，自然归零。两项规范校验严格通过。
- [ ] 未关闭 F04 或整个包与模块契约。未验证并发缓存、传递依赖锁事务、断电写入、远端认证或其他平台；未跑整仓或 GitHub Actions。

### Foshan 第三十七批局部稳定版

按 §0，能力域估算 82／81.2／77.6／87.8／0，即 **总进度 64.90%，Windows 核心 81.59%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.4 个百分点，加权增加 0.092 个百分点。

- [x] [C01：原生字符串标量读取后的临时值回收](openspec/changes/release-scalar-text-temporaries/verification.md)。六种比较及 `Len/Contains/StartsWith/EndsWith/IndexOf` 只在读完后回收已确认归当前语句所有的直接文本、插值或非原地拼接结果，不追溯变量、参数、字段、视图或函数返回。
- 源码 `f6fae6e`。Windows x64 源码 VM 与同一真实 PE 在 1,024／2,048 轮的校验和、短路计数和五行 UTF-8 原值一致。原生分配／归还事件从 90,135／90,115 增至 180,247／180,227，净余额均为 20。五个内部 Job 均正常退出；Cargo 根退出后仍有一个未确认成员，仅清退该外层 Job 并核实归零。两项规范校验严格通过。
- [ ] 未关闭 C01。只验证逻辑事件，不推断 RSS、物理内存上界或全路径无泄漏。其他临时值、逃逸与异常路径仍需单独验证；未跑整仓、跨平台或 GitHub Actions。

### Foshan 第三十八批局部稳定版

按 §0，能力域估算 82／81.65／77.6／87.8／0，即 **总进度 65.00%，Windows 核心 81.82%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.45 个百分点，加权增加 0.1035 个百分点。

- [x] [E04：Windows x64 顺序文件句柄的生命周期](openspec/changes/retire-win64-file-handles/verification.md)。关闭旧别名不再影响复用槽位的新流，流和锁分别释放；读写方向不符（含空写）返回 `InvalidPath`。64 槽占满时，新的打开请求在创建或截断文件前拒绝。
- 源码 `a829a97`。VM 和同一自链接 PE 对照双游标、写入、追加及 130 次打开关闭；PE 单独核对 63 个读流加 1 个锁占满、原文件保留和打开失败后复用。Cargo 1/1，四个内部 Job 无异常。两次外层构建均退出 0，但各有一个 MSVC `vctip` 未自然退出，分别仅清退自有 Job 并核实归零。两项规范校验严格通过。
- [ ] 未关闭 E04。标识耗尽仅做静态边界审查；满槽拒绝不表示所有 I/O 失败均可回滚。未实现并发访问或系统级锁，未跑其他平台、整仓或 GitHub Actions。

### Foshan 第三十九批局部稳定版

按 §0，能力域估算 82／82.15／77.6／87.8／0，即 **总进度 65.11%，Windows 核心 82.08%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.5 个百分点，加权增加 0.115 个百分点。

- [x] [P0 schema：WNGR1 相邻版本新增必填字段的显式补值](openspec/changes/migrate-adjacent-portable-records/verification.md)。宿主对每一跳分别提交准确的旧记录和完整目标模板。稳定 ID 保留旧值，只从模板取新增值；删除必须有合法墓碑。没有新增字段时沿用严格读取，不放宽原有导入和预检。
- 源码 `ffdeb8a`。Windows x64 实际 DLL 只构建一次，独立 C 宿主一次运行核对 1→2、2→3 的固定字节、UTF-8 和内嵌零、短缓冲、合成超限、错误版本、活句柄与原全局。首轮 C 编译误将导入库当作源码，移到 `/link` 后重编宿主通过。三个构建 Job 各清退一个未确认附属；宿主自然退出，全部 Job 归零。两项规范严格通过。
- [ ] 未关闭 P0 schema。没有自动跨版本迁移、用户脚本、文件写入或持久化保证；仍要求可信宿主提供有效指针和独占、空闲的活引擎。未跑其他平台、整仓或 GitHub Actions。

### Foshan 第四十批局部稳定版

按 §0，能力域估算 82／82.30／77.6／87.8／0，即 **总进度 65.15%，Windows 核心 82.15%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.15 个百分点，加权增加 0.0345 个百分点。

- [x] [P0 numbers：标量 float64 极值](openspec/changes/align-binary64-extrema/verification.md)。`Math.Min/Max` 遇单个 NaN 时不论参数顺序都保留另一数；混合零取最小值 -0、最大值 +0。两 NaN 沿用公开的规范位模式。VM、独立冷目录的 ABI 2 归档和自链接 Win64 PE 各核对 256 对输入和 2 组折叠，516 行均与独立整数参考相符。
- 实测源码 `930b34f` 基于 `49e770b`。Cargo 1/1，五个内部 Job 正常；两个外层构建各清退一个自有 MSVC `vctip` 并核实归零。缩短过长的需求段落后，两项严格规范通过。集成到 `4847aef` 时，`c92c287` 的 12 个变更文件与实测源码逐项相同，`81f0f13` 复用原证据与规范修订，六项运行时输入标记未变；未把合并后的整树当成已重新构建。
- [ ] 未关闭 P0 numbers。不承诺 NaN 原始载荷或符号。未验证其它原生平台、自定义浮点环境、SIMD、FMA、整仓或 GitHub Actions。

### Foshan 第四十一批局部稳定版

按 §0，能力域估算 82／82.48／77.6／87.8／0，即 **总进度 65.19%，Windows 核心 82.25%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。仅运行时领域增加 0.18 个百分点，加权增加 0.0414 个百分点。

- [x] [P0 reload／C04：热更迁移首错定位](openspec/changes/locate-first-hot-global-conflict/verification.md)。多个保留值冲突时，按候选工程已检查的冷初始化顺序选择首错，不以哈希遍历或 import 的文本顺序代替。诊断指向候选文件和声明范围，安全点摘要只附位置；显式 schema 预检仍优先。
- 实测源码 `371c8c1`。Windows VM 直接装载、内存安全点、预检和实际链接的 C 导出回调共 4/4 通过。拒绝后旧状态和授权仍有效，兼容候选可以提交。首轮 1/4，纠正测试对独立依赖顺序及归档路径的预期后通过，生产源码未变。两轮 Cargo 各清退一个未确认的自有 Job 附属并核实归零；两项严格规范通过。
- [ ] 未关闭 P0 reload 或 C04。未测独立 DLL、实际文件监听、原生代码换装、旧代回收或长期并发；未跑整仓、其他平台或 GitHub Actions。

### Foshan 第四十二、四十三批联合局部稳定版

按 §0，能力域估算 82／82.74／77.78／87.8／0，即 **总进度 65.30%，Windows 核心 82.38%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。运行时增加 0.26 个百分点，标准库与工具增加 0.18 个百分点，加权增加 0.1048 个百分点。

- [x] [W42：Win64 字符串标准错误输出](openspec/changes/lower-win64-text-stderr/verification.md)。`Io.Eprintln(string)` 对参数求值一次。源码 VM、冷归档 VM 和默认自链接 PE 的 stdout 各 29 字节、应用 stderr 各 56 字节，逐字节相符。空行、内嵌 NUL、中文、补充字符和末尾已有 LF 均按预期保留，程序继续执行；只有冷归档的安装通知单独核对。
- [x] [W43：UUID v4／v7](openspec/changes/align-win64-uuid/verification.md)。三路分别生成 64 对，检查格式、版本、变体和 v7 大端 Unix 毫秒时间窗。各路 128 条标识在样本内无重复，去掉时间后各有 64 个不同 v7 尾部。不要求三路随机字节相同。
- 联合源码 `33f11bb`，含实测 FS 对象的候选 `b86638a`。一次离线 Cargo 精确运行 2/2 通过，十个内部 Job 无异常；运行时构建和 Cargo 各有一个未确认的附属进程，仅清退各自的外层 Job 并核实归零。两项变更及两项规范严格校验通过。
- [ ] 未关闭 P0 strings／runtime。W42 的单独 AOT 导入与拒绝测试本轮未跑；未注入写入或随机源故障，不承诺跨流顺序、UUID 绝对唯一或严格递增。未验 hosted、原生测试宿主、整仓、其他平台或 GitHub Actions。

### Foshan 第四十四、四十五批联合局部稳定版

按 §0，能力域估算 82／82.96／78.20／87.8／0，即 **总进度 65.45%，Windows 核心 82.49%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。运行时增加 0.22 个百分点，标准库与工具增加 0.42 个百分点，加权增加 0.1556 个百分点。

- [x] [W44：普通同步调用的整数 Rc／Arc 临时参数](openspec/changes/check-direct-strong-temporaries/verification.md)。已证明不留存引用的直调和扩展调用按求值顺序登记新建与 Clone 的所有权，借用参数不释放。定向测试 9/9；同一 Win64 PE 从 32 增至 64 轮，新增分配、释放各 128 次。可恢复退出按生成的 IR 核对，不把增量等额当成全程序零泄漏或 RSS 结论。
- [x] [W45：Wang SoA 有序行索引查询](openspec/changes/query-ordered-soa-rows/verification.md)。支持整窗校验、同键上下界和闭区间对应的半开槽范围。VM 和原生各 16/16；原示例 27 字节、独立线性参考 336 行 5,305 字节，源码 VM、隔离冷包 VM 和默认自链接 PE 分别逐字节相符。快速查询只检查探测到的行号，键或索引可能变化时必须重新排序或先做整窗校验。
- 合并源码 `dc1231a`。W44 初编因测试助手的 Arc 类型不匹配而中止，尚未跑用例；仅修测试后通过。两个 Cargo Job 均已归零，第二个只清退本 Job 内一个未确认的附属进程。W45 的 14 个 Job 全部自然归零。两项变更及 SoA 规范严格校验通过。
- [ ] 未关闭 P0 memory、IR 或 containers。普通任务相邻对照未跑，未证明任意调用、跨线程寿命、性能或零分配；未跑整仓、其他平台或 GitHub Actions。

### Foshan 第四十六批局部稳定版

按 §0，能力域估算 82.24／82.96／78.60／87.8／0，即 **总进度 65.60%，Windows 核心 82.61%，其他四平台正式验收 0%**。完整基础契约仍为 1/25。语言语义增加 0.24 个百分点，标准库与工具增加 0.40 个百分点，加权增加 0.1528 个百分点。

- [x] [P0 modules／F04：传递依赖的锁与检出一致](openspec/changes/honor-transitive-package-pins/verification.md)。普通解析按依赖名和准确 Git 来源选取应用锁与声明包独立锁；只有一方固定时遵从该提交，两方冲突则拒绝。显式升级分支须准确取得新提交并符合所有适用的独立锁，不能替库改锁。同一图不允许后续依赖替换已读取的检出。所有清单与锁（包括 Git 叶包）通过校验后才写根锁，解析失败保留相关锁文件或原本的缺失状态。
- 源码 `2f0542b`，仅修测试后的实测提交 `88f6e0c`。首轮夹具把另一条合法依赖的缓存行为误当作全局回滚义务；改用两个都已更新的独立父锁，保留混合冲突对照和检出断言。原 CLI 字节未变，直接依赖、传递菱形图、纯路径三例 3/3，变更与规范严格校验 2/2。两轮 Cargo 各清退本 Job 中一个未确认的附属进程，均核实归零。
- [ ] 未关闭 P0 modules 或 F04。未证明缓存回滚、跨进程并发隔离、系统写入失败或断电恢复、远端身份或真实持续监听；未跑整仓、其他平台或 GitHub Actions。
