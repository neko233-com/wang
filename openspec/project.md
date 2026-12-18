# Wang — OpenSpec 项目上下文

> 本文件是 Wang 语言规格体系的入口。任何语法、语义、运行时、工具链改动，先改规格，再改代码。
> 事实来源：`crates/wang-core/src/*` 与 `crates/wang-cli/src/main.rs` 的实际实现（2026-12 基线）。

## 0. 规格治理

基座重构期直接在本地 `main` 开发和集中测试；[本地验收规范](specs/local-development/spec.md) 适用。稳定且用户明确恢复远端流程后才处理 PR。

统一入口：[基础规范](specs/foundation/spec.md) · [效应契约](specs/effect-contracts/spec.md) · [25 项决策与验收](../docs/foundation.md)。对所有能力使用同一模板：用途和非目标、涉及的契约 ID、状态与平台、输入及成本、正常语义、拒绝语义、兼容/迁移、验证证据。每条 MUST 至少有可执行正例；可能拒绝的路径另有负例。源码、文档与规格冲突时先登记差异，不能通过删除真实验收遮蔽缺口。

决策优先级：当前用户授权的破坏性变更 → 基础规范 → 具体能力规范 → 使用文档。变更提案、归档、旧测试次数和未来计划不是现役接口。跨能力冲突须同步修订，不能默默保留两个默认后端或两个类型定义。

[wang2cpp 退役规范](specs/native-source-export-retirement/spec.md)取代旧导出约定。`changes/` 现行需求不再要求生成旧后端产物。旧提案中的旧能力 ID 和验证记录只用于追溯，不代表仍有该后端；拒绝旧入口、禁止生成及原生宿主边界仍有明确规格。归档混合历史变更时先核对仍有效的需求，不把历史通过数计入主线。外部消费者另按[调用方迁移清单](../docs/aot.md#consumers)处理。

## 1. 项目是什么

**长期架构约束**：见 [实现语言与自托管路线](../docs/implementation-policy.md)。业务优先。“自托管”指 Wang 用自身语言实现内置标准库、官方二方库、工具和 App，不指改写语言本身。正式底座用 Rust，Linux 静态 musl；代码生成、平台抽象、内存分配、JIT（如有）及底层运行时允许保留原生实现。

Wang 是面向游戏行业的**同一门语言全栈**方案：客户端与后端用同一种语法、同一套标准库、同一套热更模型。
设计取舍明确吸收 Go（简单、协程、包管理）与 Java（普通注解是元数据，效应注解要验证）的优点：

- `struct` 为有限定布局的值，`class` 为引用对象，两者不再兼容别名。
- 解释器是语义基准，Cranelift 是唯一原生后端，默认原生构建不回退 VM。`.wanglib` 或显式 VM 包单列实际消费；Wasm 是实验目标。
- 注解（`@name(k = v)`）可标在 class / field / fn / global，编译期保留，运行期通过 `reflect.*` 读取
- `interface` + `implements` 显式契约，调用按运行时类动态分派
- 内置容器泛型 `List<T>` / `Map<K, V>` / `Set<T>` / `Queue<T>`
- 有限普通自由函数使用限定槽位实例化；单只读字段泛型类按构造实参生成具体实例，其他类形状不以擦除执行
- 官方 `log` 命名空间：级别过滤、结构化字段、JSON Lines、按大小滚动
- 热更是一等公民：`hot var` 全局 + 解释器进程内重载 + `.wanglib` 整模块替换
- Android / iOS 以平台标记 `.wanglib` 作为业务热更交付
- 包管理用 Git tag，不需要自建 registry

## 2. 状态标签（全仓库统一，禁止自造）

| 标签 | 含义 | 判定标准 |
|---|---|---|
| `[implemented]` | 已在源码实现且实机可运行 | 有对应源码路径，且能用 `wang run` / `wang check` 复现 |
| `[partial]` | 已实现但有明确残缺或已知缺陷 | 必须写出残缺项与对应源码位置，禁止只写"基本可用" |
| `[planned]` | 仅设计/占位 | 允许出现在规格与路线图，禁止在 README/文档里写成已支持 |

当前整体状态见 [主线计划](../PLAN.md) 与 [能力路线图](../docs/roadmap.md)。

## 3. 规格目录约定（capability）

每个 capability 一个目录：`openspec/specs/<capability>/spec.md`。
capability 之间不重叠；一条需求只归属一个 capability，跨领域行为在依赖方用 "SHALL 遵循 `<capability>`" 引用。

> 2026-12-06 产品方向追加：异步（`async-await`）、`.wanglib` 热更包（`wanglib-packaging`）、无 GC 内存模型（`ownership-memory`）三项；随后追加接口契约（`interfaces-contracts`）、官方日志（`logging`）、容器工作流（`container-workflows`）、移动端热更（`mobile-hot-update`）、打包模式（`build-profiles`）、性能分析（`profiler`）、在线诊断（`runtime-analysis`）七项，当时共 31 个 capability（新增 `stdlib-platform`、`aot-plugin-host`、`extensions`、`linq`）。
> **状态（截至 2026-12-06 构建实测）**：`async`/`await` 已落语法与确定性求值（状态机/调度器 `[planned]`）；`build-lib` + `.wanglib` 装载/热替换已可用；`interface` 解释器/AOT 动态分派可用；`log` native/AOT 可用、wasm 仅 console；`wang docker init` 实测、`build/run` 已接线但本机无 Docker；Android/iOS 仅 target 元数据，宿主桥接 `[partial]`；`ownership-memory` 仍为 `[planned]`（当前 `Rc<RefCell>` 为过渡）。

| # | capability | 覆盖范围 | 主要源码 |
|---|---|---|---|
| 1 | `language-core` | 词法、声明、语句、表达式、模块、入口 | `lexer.rs` `parser.rs` `ast.rs` |
| 2 | `type-system-generics` | 类型、隐式转换、容器泛型、struct 字面量 | `types.rs` `checker.rs` |
| 3 | `annotations-reflection` | 注解语法、元数据保留、`reflect.*` | `ast.rs` `checker.rs` `builtins.rs` |
| 4 | `interpreter` | VM 执行、值语义、错误与退出码 | `interp.rs` `value.rs` |
| 5 | `native-source-export-retirement` | C++ 源码导出已退役，旧参数应拒绝且不生成产物 | `wang-cli/src/main.rs`、`crates/wang-cli/tests/cli_tools.rs` |
| 6 | `wasm-target` | wasm32 目标与浏览器包 | `wasm_bundle.rs`、`crates/wang-wasm` |
| 7 | `hot-reload-modules` | `hot var`、进程内热重载、模块热装卸 | `interp.rs` `loader.rs` `wang-cli/src/main.rs` |
| 8 | `package-registry-git` | `wang.toml`、git tag 依赖、`wang.lock`、缓存 | `manifest.rs` `loader.rs` |
| 9 | `stdlib-network` | TCP / UDP / WebSocket | `net.rs` `builtins.rs` |
| 10 | `stdlib-serialization` | JSON / YAML | `builtins.rs` |
| 11 | `testing-runner` | `@test` + 并行 `wang test` | `testing.rs` |
| 12 | `task-runner` | `wang.tasks.toml` + `wang task` | `tasks.rs` |
| 13 | `coroutines` | `wang func` 协程模型 | `lexer.rs` `parser.rs` `interp.rs` |
| 14 | `gc-memory` | 引用计数、对象存活、环引用泄漏边界 | `value.rs` `interp.rs` |
| 15 | `engine-runtime` | 引擎对象模型、系统调度、复制/序列化钩子 | 规划层，基于 `annotations-reflection` |
| 16 | `tooling-lsp` | CLI、格式化、LSP、编辑器扩展 | `wang-cli/src/main.rs` `editors/vscode` |
| 17 | `async-await` | `async fn` / `await`、状态机、无 GC 异步 | `ast.rs` `parser.rs` `checker.rs` `interp.rs` |
| 18 | `wanglib-packaging` | `.wanglib` 包结构、build-lib、装载/卸载语义 | `wanglib.rs` |
| 19 | `ownership-memory` | 值类型 / 所有权 / 显式堆与 arena，逐步替换引用计数 | `value.rs`（现状 `Rc<RefCell>`） |
| 20 | `distribution` | 官网、下载、安装器、交叉编译矩阵、draft release | `site/` `scripts/install.*` `.github/workflows/release.yml` |
| 21 | `interfaces-contracts` | `interface`、`implements`、接口动态分派 | `lexer.rs` `parser.rs` `checker.rs` `interp.rs` `wang-aot/src/lib.rs` |
| 22 | `logging` | `log` 命名空间、级别、结构化字段、滚动文件 | `logging.rs` `builtins.rs` |
| 23 | `container-workflows` | `wang docker` 生成与调用 Docker | `wang-cli/src/main.rs` |
| 24 | `mobile-hot-update` | Android/iOS `.wanglib` target 与平台合规 | `wanglib.rs` `wang-cli/src/main.rs` |
| 25 | `build-profiles` | `server` / `app` / `lib` 打包模式与元数据 | `wang-cli/src/main.rs` `wang-aot/src/lib.rs` |
| 26 | `profiler` | `wang pprof` 解释器函数级性能分析 | `profiler.rs` `interp.rs` `wang-cli/src/main.rs` |
| 27 | `runtime-analysis` | `wang analysis` 在线堆/栈/性能/错误分析 | `analysis.rs` `interp.rs` `value.rs` `wang-cli/src/main.rs` |
| 28 | `stdlib-platform` | `uuid` / `crypto` / `compress` / `http` 客户端 | `builtins.rs` `checker.rs` |
| 29 | `aot-plugin-host` | AOT 宿主内嵌 VM 与 `.wanglib` 插件槽（目标） | `wang-aot/src/lib.rs` `wanglib.rs`（未来 host） |
| 30 | `extensions` | UFCS 扩展方法：自由函数首参数接收者 | `checker.rs` `interp.rs` `wang-aot/src/lib.rs` |
| 31 | `linq` | 集合查询与命名函数引用 | `checker.rs` `builtins.rs` `wang-aot/src/lib.rs` |
| 32 | `ffi-dllimport` | 动态库与 C ABI 类型映射 | `ffi_abi.rs` `ffi_loader.rs` |
| 33 | `gc-free-mode` | 引擎热路径内存约束 | `value.rs` `interp.rs` |
| 34 | `json-order` | 独立的有序对象模型 | `json_order.rs` |
| 35 | `module-gating` | 项目模块策略与装载校验 | `manifest.rs` `wanglib.rs` |
| 36 | `module-trimming` | 静态可达性与裁切报告 | `driver.rs` `crates/wang-aot` |
| 37 | `parity` | 解释器与严格 Cranelift 一致性；归档消费、显式 VM 包和实验 Wasm 分别记录 | `docs/parity.md` |
| 38 | `stdlib-bytes` | 字节数组与零拷贝视图 | `value.rs` `builtins.rs` |
| 39 | `stdlib-crypto-parity` | Go 密码库互操作约束 | `builtins.rs` |
| 40 | `stdlib-fs` | 文件系统沙箱与 OS | `stdlib/Fs.wang` `stdlib/Os.wang` |
| 41 | `stdlib-io` | 句柄、流与轮询 | `stdlib/Io.wang` |
| 42 | `stdlib-server` | TCP 服务与帧 RPC | `server.rs` `stdlib/Server.wang` |
| 43 | `stdlib-sync` | 并发同步原语 | `stdlib/Sync.wang` |
| 44 | `stdlib-bigint` | 任意精度整数、商余与进制 | `stdlib/BigInt.wang` |
| 45 | `stdlib-decimal` | 精确十进制数和显式舍入 | `stdlib/Decimal.wang` |
| 46 | `stdlib-flags` | 参数解析 | `stdlib/Flags.wang` |
| 47 | `stdlib-heap` | 稳定优先队列 | `stdlib/Heap.wang` |
| 48 | `stdlib-timer` | 显式推进的定时调度 | `stdlib/Timer.wang` |
| 49 | `stdlib-csvstream` | 分块分隔文本 | `stdlib/CsvStream.wang` |
| 50 | `stdlib-utf8` | 标量与增量校验 | `stdlib/Utf8.wang` |
| 51 | `stdlib-uri` | 引用与表单 | `stdlib/Uri.wang` |
| 52 | `stdlib-framing` | 长度前缀与分块解帧 | `stdlib/Framing.wang` |
| 53 | `stdlib-checksum` | 增量校验与分块合并 | `stdlib/Checksum.wang` |

索引覆盖以上能力。用 `openspec list --specs` 查清单，用 `openspec show <capability> --type spec` 定位契约。以上各项是规格索引，不代表所有实现均已交付。

## 4. 单条需求写法（强制格式）

```
### Requirement: R<capability 内序号>-<slug> — 标题 [状态]
<一句话 MUST/SHALL 陈述，用可判定的动词。>

- 依据：`crates/wang-core/src/xxx.rs`
- 约束：<边界、异常、错误文案要求>

#### Scenario: 场景名称
- **Given** ... **When** ... **Then** ...
```

规则：

1. 每条需求必须有唯一编号（如 `R1-lex-keywords`），编号在 capability 内不复用、不重排。
2. MUST / SHALL 只用于**当前或未来必须成立**的行为；`[planned]` 的需求同样用 SHALL，但必须标 `[planned]`，表示"目标契约"，不得被引用为已实现。
3. 每个场景必须是可观测的：Given 给输入文件内容，When 给命令，Then 给输出/退出码/诊断文本片段。
4. 状态必须与源码一致；不确定时降级为 `[partial]` 并写明缺口。
5. 禁止写"性能优秀""易用"这类不可判定描述；性能需求必须给可测量指标与测量命令。
6. 变更流程：`openspec/changes/<change-id>/` 下 `proposal.md`（为什么/影响）、`design.md`（怎么做/取舍）、`tasks.md`（可勾选任务，含验收命令），需求增量写入 `specs/<capability>/spec.md`，按 ADDED、MODIFIED 或 REMOVED Requirements 分组。运行 `openspec validate --all --strict --no-interactive`，实际验证和评审通过后再用 `openspec archive <change-id>` 合入基线并归档。

## 5. 与其它文档的关系

| 文档 | 职责 | 不写什么 |
|---|---|---|
| `openspec/specs/**` | 契约：必须成立的行为 | 教程、示例大合集 |
| `docs/**` | 面向使用者的解释与示例 | 未实现的语法当作已实现 |
| `PLAN.md` | 执行计划、里程碑、W1–W6 工作域 | 单条需求的验收细节 |
| `AGENTS.md` | 贡献规则、门禁、发布 | 语言语义定义 |

交叉验证：`docs/language-reference.md` 的每个语法点都应能对应到本目录某条需求的编号。

## 6. 验证入口（本机命令示例）

```powershell
cargo build
.\target\debug\wang.exe version                       # wang 1.0.0
.\target\debug\wang.exe run examples\hello.wang       # hello wang, total = 10
.\target\debug\wang.exe run examples\tour.wang        # 7 行输出
.\target\debug\wang.exe check examples\hello.wang     # ok: 1 module(s), ...
```

注意：

- 仓库根目录**不是** Wang 包（没有 `wang.toml`），`wang check .` 会失败；对文件路径或包目录使用。
- `wang build` / `wang test` / `wang task` 已可用，不是桩：AOT、并行测试、任务运行器均有实机证据。规格中对应需求按实测状态标注。
- `cargo fmt --all --check` 当前失败（源码未格式化），不作为门禁；Wang 源码格式化用 `wang format`，禁止缩写 `fmt`。
