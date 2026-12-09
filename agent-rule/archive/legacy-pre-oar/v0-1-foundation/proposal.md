# 提案：v0.1 foundation — 把可跑的解析器/解释器变成可发布的语言基线

- 变更 ID：`v0-1-foundation`
- 状态：accepted（规格已落地，实现按 `tasks.md` 推进）
- 关联规格：[`../../project.md`](../../project.md)、[`../../specs/language-core/spec.md`](../../specs/language-core/spec.md)

## 1. 为什么现在做

当前仓库已经具备一条完整可跑的主干：`lexer → parser → checker → interp`，`examples/hello.wang` 与 `examples/tour.wang` 在本机与 CI 口径下都能正确输出。但对外仍是"能跑的 demo"，不是"可发布的语言基线"，具体缺口：

| 缺口 | 现状 | 后果 |
|---|---|---|
| 没有契约 | 语法/语义只存在于源码里 | 任何人改 parser 都可能悄悄改语义，AOT/Wasm 无法对齐 |
| 没有文档 | 使用者只能读 `examples/` | 关键字、注解、stdlib 全靠猜 |
| 没有编辑器支持 | `.wang` 在 VS Code 里是纯文本 | 无法吸引早期使用者 |
| 没有 CI/发布 | 三平台构建靠手工 | 回归不可见，产物不可追溯 |
| 曾有三个桩子命令 | `build/test/task` 曾直接返回 not implemented | 用户误以为可用；**截至 2026-12-06 已全部落地**（AOT 打通、test/task 基础可用） |

本变更的目标：**把"已实现的能力"锁成契约，把"没实现的能力"明确标成规划，并让仓库具备持续交付的最低闭环。**

## 2. 变更内容（in scope）

1. **规格体系**：`agent-rule/project.md` + 16 个 capability 规格，每条需求带 `[implemented] / [partial] / [planned]` 与源码依据。
2. **使用者文档**：`README.md`、`PLAN.md`、`AGENTS.md`、`docs/` 九篇（语言参考、包管理、标准库、风格、嵌入、热更、AOT、Wasm、路线图）。
3. **编辑器**：`editors/vscode` 零依赖语法高亮扩展（TextMate + language-configuration）。
4. **交付流水线**：`.github/workflows/ci.yml`（三平台 check/build/test + smoke 断言）、`release.yml`（tag 触发四目标产物）。
5. **法律与忽略规则**：`LICENSE`（MIT）、`.gitignore`。

## 3. 明确不做（out of scope）

- 不在本变更里实现异步状态机/调度器与无 GC 内存模型（async 语法、`.wanglib` 打包装载、wasm bundle 已随本轮实现落地，见第 7 节状态列）。
- 不在本变更里实现 Wasm 目标（`wasm_bundle.rs` 仍为桩）。
- 不修改任何 `.rs` / `Cargo.*`：源码推进（AOT、`go`、test/task、方法修复）由 MainAgent 车道完成，本变更负责把它们写进契约与文档。
- 不做 registry 服务端；包管理继续走 Git tag + 本地缓存。

## 4. 影响分析

| 影响面 | 说明 |
|---|---|
| 使用者 | 首次可以按文档写程序；能分清"能用"和"规划中" |
| 贡献者 | 改动前必须先改规格；文件所有权与门禁由 `AGENTS.md` + `PLAN.md` 定义 |
| 发布 | 打 `v*` tag 即产出四平台压缩包，版本号取自 workspace version |
| 兼容性 | 本变更纯文档/配置，对语言语义零影响；`wang run` / `wang check` 行为不变 |
| 风险 | 文档与源码漂移 → 用"每条需求绑定源码路径 + 状态标签"缓解；CI 单点红 → fmt 先非门禁 |

## 5. 验收（整体）

| # | 验收项 | 命令 / 观察 |
|---|---|---|
| A1 | 语言主干未被破坏 | `wang run examples\hello.wang` 输出 `hello wang, total = 10`；`wang run examples\tour.wang` 输出 7 行 |
| A2 | 规格完整 | `agent-rule/specs/` 下 16 个 capability 目录各有 `spec.md`，每条需求有状态标签与源码依据 |
| A3 | 文档可交叉跳转 | `docs/` 九篇互相链接的相对路径全部存在 |
| A4 | 编辑器可加载 | `editors/vscode/package.json`、`language-configuration.json`、`syntaxes/wang.tmLanguage.json` 均能被 JSON 解析器解析，且 grammar 的 `#include` 全部有对应 repository 键 |
| A5 | CI 可用 | `ci.yml` 在 ubuntu/windows/macos 上 `cargo check/build/test` 通过；smoke 断言 hello 与 tour 输出 |
| A6 | 发布可用 | 打 tag 后 `release.yml` 产出 `wang-<version>-<target>.zip` 四项并附加到 Release |
| A7 | 无虚假声明 | 全仓库检索 `async`、`wanglib` 等，规划项均带 `[planned]` 标注 |
| A8 | AOT 与解释器逐值一致 | 四个示例各跑一次：`wang run examples\tour.wang` 与 `wang build --target native examples\tour.wang -o dist` 后运行产物，`diff` 为空 |

## 7. 产品方向追加能力（2026-12-06 追加；状态截至 22:10 构建实测）

| 能力 | 契约要点 | 状态 | 对应规格 |
|---|---|---|---|
| async/await | 参照 C# ETTask / Rust Future；无 GC、可池化、零分配为最终目标 | `[implemented]` 语法 + 确定性同步求值（`async fn` 含类内方法、嵌套 `await`、`async fn main`）；状态机/调度器/池化/取消 `[planned]` | [`../../specs/async-await/spec.md`](../../specs/async-await/spec.md) |
| 无 GC 内存模型 | 值类型 + 所有权/借用 + 显式堆/arena；引用计数仅过渡；禁止宣称 tracing GC | `[planned]` | [`../../specs/ownership-memory/spec.md`](../../specs/ownership-memory/spec.md) |
| `.wanglib` 热更包 | 业务代码热更、解释执行；卸载旧模块 + 装载新模块、完全接管，不做 C# partial | `[implemented]` 打包 + 装载 + 监听替换（源码归档）；ABI 版本/校验 `[planned]` | [`../../specs/wanglib-packaging/spec.md`](../../specs/wanglib-packaging/spec.md) |
| 构建入口 | `build-bin` / `build-lib`，`build` 保留 `--target native\|wasm` | `[implemented]`（`wang --help` 可见三条入口） | [`../../specs/wanglib-packaging/spec.md`](../../specs/wanglib-packaging/spec.md) |
| wasm 目标 | 自包含 web bundle + C ABI | `[implemented]`（`index.html` / `wang_wasm.wasm` / `bundle.json`）；浏览器侧 SDK `[planned]` | [`../../specs/wasm-target/spec.md`](../../specs/wasm-target/spec.md) |

## 6. 后续变更（预留）

| 变更 ID | 主题 | 依赖 |
|---|---|---|
| `v0-2-checker-fix` | 修 class 方法参数类型丢失、补 struct 字面量完整性校验 | 本变更的 `type-system-generics` 规格 |
| `v0-3-coroutines` | `go` 语法 + 调度器 | `coroutines` 规格 |
| `v0-4-test-task` | `@test` + 并行测试、`wang.tasks.toml` | `testing-runner` / `task-runner` 规格 |
| `v0-5-aot` | wang2cpp + `wang_rt` | `aot-wang2cpp` 规格 + 解释器差异测试 |
