# Wang 路线图

> 本图是**能力演进视图**：按阶段列出要达到的能力与可观察的退出条件。执行计划、人手与车道划分见 [`../PLAN.md`](../PLAN.md)；单条需求契约在 `openspec/specs/**`，源码事实基线以 `crates/wang-core/src/` 与 `crates/wang-cli/src/main.rs` 为准。
> 状态标签：`[implemented]` / `[partial]` / `[planned]`，与 [`../openspec/project.md`](../openspec/project.md) 第 2 节一致。

## 1. 阶段时间轴

### v0.1 — 解释器基线（当前）[implemented]

- **主题**：一门可运行的游戏脚本语言，解释器 + 基础工具链打通。
- **关键能力**：
  - 词法、语法、类型检查与解释执行；`class`/`struct`、字段、注解、反射元数据 [implemented]
  - 内置容器 `List` / `Map` / `Set` / `Queue`，JSON / YAML，math / random / 字符串与容器方法 [implemented]
  - `hot var` + `wang run -w` 进程内重载 [implemented]；模块级增量装卸 [partial]
  - Git tag 包管理、`wang.lock`、依赖解析 [implemented]
  - native TCP/UDP/WebSocket [implemented]
  - `go` 协程基础版 [implemented]（`std::thread` 级并发，无 join/取消）；`wang test` / `wang task` 基础版 [implemented]
  - class 方法调用链已通；方法参数参与算术已修复，回归测试尚未入库 [implemented（缺回归测试）]
  - native AOT / wang2cpp [implemented]：`--target native` 一条命令产出 exe；hello、class（含反射）、coroutine、tour（含 JSON/YAML）产物与解释器逐值一致（diff 为空）
- **退出条件（已满足）**：`wang run examples\hello.wang` 与 `examples\tour.wang` 实机通过；`wang check <文件>` 输出模块/函数/结构体计数；`wang build --target native examples\tour.wang -o dist` 产出 `tour.exe` 且输出与解释器 diff 为空。

### v0.3 — 语言补全 [planned]

- **主题**：补齐语言一致性与可用性，把基础版能力补到稳定。
- **关键能力**：
  - class 方法语义与规格对齐；为已修复的方法算术补回归测试
  - 表达式与语句覆盖补全（遍历形态、错误诊断质量）；检查期诊断可直接被编辑器消费
  - `go` 协程完善：调度、值传递、生命周期与取消（基础版已在 v0.1 落地）
  - `wang test` / `wang task` 完善：用例隔离、filter/verbose、输出捕获（基础版已在 v0.1 落地）
  - GC 现状明确化：引用计数 + 循环回收策略定型；热更时对象存活规则写入规格
- **退出条件（可观察）**：
  - 方法算术样例输出与规格一致，且有回归用例锁定
  - `wang test <路径>` 并行跑通 `@test` 函数并输出通过/失败计数
  - 并发样例（`go` 启动自由函数）在 native 解释器内可运行、可回收
  - 差异测试套件覆盖核心内置函数，解释器输出与规格样例一致

### v0.5 — 热更包 / wasm MVP 达成，剩余基线与状态机 [planned]

- **主题**：native AOT 出包已在 v0.1 打通；`.wanglib` 打包装载与 wasm 产物 MVP 已达成；本里程碑收敛剩余工程项。
- **已达成（2026-12-06 22:10 实测）**：
  - `.wanglib` [implemented]：`wang build-lib examples\tour.wang -o tour.wanglib` 出包（1 KB）；`wang run tour.wanglib` 安装 `tour v0.1.0` 并输出 7 行
  - wasm 产物 MVP [implemented]：`wang build --target wasm examples\hello.wang -o dist` 产出三件套 `index.html` / `wang_wasm.wasm` / `bundle.json`，内嵌运行时约 926 KB（见 [`./wasm.md`](./wasm.md)）
- **剩余 `[planned]`**：
  - 体积基线：同功能 AOT 产物与 Go 程序对照测量，记录字节数比值，后续版本不无依据上涨
  - async 状态机/调度器：当前仅语法 + 确定性求值；无分配状态机、续接与调度待落地
  - `.wanglib` 版本/签名：包 ABI 版本与校验和，装载前校验、不兼容拒绝并报诊断
  - 差异测试套件：覆盖核心内置函数；错误诊断在解释器与 AOT 两条路径一致
- **退出条件（可观察）**：
  - 已验证：`build-lib` 出包 + `run *.wanglib` 装载输出与解释器一致；wasm 三件套非空可被静态服务加载
  - 待验：体积对照比值入基线文档；async 状态机续跑用例；包 ABI 校验拒绝路径；差异测试套件全绿

### v0.8 — 三后端可用 + 热更生产化 [planned]

- **主题**：wasm 跑通样例；热更按模块替换达生产级；反射驱动引擎绑定。
- **关键能力**：
  - 引擎运行时：引擎对象模型、系统调度、复制/序列化钩子、注解驱动的引擎绑定（基于反射元数据）
  - 模块级热装卸落地：模块 id、符号表版本、活跃帧保护、两阶段切换（见 [`./hot-reload.md`](./hot-reload.md) 第 4 节）
  - wasm 后端跑通 `tour.wang`：stdlib 在 wasm 下裁剪可用面，`net`/`ws`/`fs` 返回后端不可用诊断
  - 格式化、工程检查、发布脚本等工具链补全
- **退出条件（可观察）**：
  - 双模块工程只改一个函数体时，仅该模块重载，其他模块在途帧不失效
  - wasm 产物在浏览器加载并执行样例，7 行输出与解释器逐字节一致
  - wasm 下调用 `net.tcp_connect` 返回后端不可用诊断，实例不 panic

### v1.0 — 生态与稳定兼容 [planned]

- **主题**：接口稳定，可被第三方工程与库依赖。
- **关键能力**：
  - 语言语义冻结：语法、类型规则、内置函数行为进入兼容承诺期
  - 包管理生态：库包约定、版本解析、锁文件稳定性；示例与模板
  - AOT 与 Wasm 两条后端覆盖 v0.3 后的稳定语言子集；性能基线可测量
  - LSP 骨架：跳转定义、补全、诊断；编辑器高亮与配置配套
  - 文档体系：语言参考、标准库、嵌入指南、引擎集成指南成体系
- **退出条件（可观察）**：
  - 对外 API（嵌入 crate、CLI、包格式）标注稳定/演进；破坏性变更有迁移路径
  - 核心样例与第三方示例在受支持后端上输出一致
  - LSP 对 `.wang` 文件可跳转定义并报诊断，响应可测量
  - 版本号 1.0.0，仓库发布正式 Release

## 2. 能力 → 版本矩阵

| 类别 | 能力 | v0.1 | v0.3 | v0.5 | v0.8 | v1.0 |
|---|---|---|---|---|---|---|
| 语言 | 解析 / 类型检查 / 解释执行 | implemented | 完善 | 复用 | 复用 | 冻结 |
| 语言 | class 方法与字段 | implemented（缺回归测试） | 对齐规格 | 已设计 | 复用 | 冻结 |
| 语言 | 容器泛型 List/Map/Set/Queue | implemented | 完善 | 已设计 | 复用 | 冻结 |
| 语言 | JSON / YAML | implemented | 完善 | 受限 | 复用 | 冻结 |
| 语言 | 注解与反射 | implemented | 完善 | 受限 | 复用 | 冻结 |
| 语言 | `go` 协程 | implemented（基础） | 完善调度/生命周期 | 复用 | 复用 | 稳定 |
| 语言 | async/await | — | 语法 + 确定性求值 | 状态机/调度器 planned | 复用 | 稳定 |
| 运行时 | 引用计数 / GC | partial | 策略定型 | 受限 | 复用 | 稳定 |
| 运行时 | `hot var` 进程内重载 | implemented | 完善 | — | 模块级装卸 | 稳定 |
| 运行时 | native TCP/UDP/WebSocket | implemented | 完善 | — | — | 稳定 |
| 运行时 | AOT 原生产物 | implemented（出包跑通） | 复用 | `.wanglib` 打包/装载已落地 | 完善 | 稳定 |
| 运行时 | Wasm 浏览器包 | partial（ABI 骨架） | — | implemented（MVP 三件套） | 浏览器跑通样例 | 稳定 |
| 工具链 | CLI（run/check/new/get/add/clean） | implemented | 完善 | 接入 AOT/wasm | 完善 | 稳定 |
| 工具链 | `wang test` / `wang task` | implemented（基础） | 完善隔离/过滤 | — | 完善 | 稳定 |
| 工具链 | LSP / 编辑器扩展 | planned | — | — | — | 骨架落地 |
| 引擎 | 引擎对象模型 / 调度 / 序列化钩子 | — | — | — | planned | implemented |
| 引擎 | 引擎原生函数绑定（extern 注册表） | 机制 implemented | 完善 | AOT 桥 | 注册表化 | 稳定 |

## 3. 明确不做的事

以下方向在当前与可预见版本内**不规划**，避免路线膨胀：

- **不做 GC 之外的复杂内存模型**：不引入手动指针、所有权借用、分代堆调优旋钮；回收模型以解释器引用计数为基线，循环回收策略在 v0.3 定型，不另起一套内存语义。
- **不做宏系统**：不提供语法宏、过程宏或编译期代码生成；元编程走注解 + 反射路线。
- **不做多重继承**：class 之间不支持多继承；复用通过组合与接口式约定解决。
- **不做用户自定义泛型**：泛型仅限内置容器；`class Box<T>` 不纳入近期目标。
- **不做 async/await 关键字体系**：并发模型以 `go` 协程为基线，不叠加第二套异步语法。
- **不做自带包 registry**：包分发走 Git tag 与锁文件，不自建中央仓库。
- **不做动态加载原生 DLL 的通用 foreign-function 机制**：extern 绑定按引擎/宿主注册表按需提供。

## 4. 与 PLAN.md 的分工

| 文档 | 回答的问题 | 不写什么 |
|---|---|---|
| [`../PLAN.md`](../PLAN.md) | 执行计划：里程碑排序、工作车道、任务拆解、依赖关系与当前进度 | 单条能力的语义细节、长期版本承诺 |
| 本文件（`docs/roadmap.md`） | 能力演进：每个阶段要达到什么、退出条件如何观察、能力落在哪个版本 | 任务分配、排期日期、车道细节 |

两者冲突时，执行节奏以 `PLAN.md` 为准；能力口径以 `openspec/specs/**` 与源码为准。
