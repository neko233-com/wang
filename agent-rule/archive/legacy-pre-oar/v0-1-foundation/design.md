# 设计：v0-1-foundation

> 本文只记录**决策与取舍**，不复述规格条文。需求正文见 [`../../specs/`](../../specs/)。

## 1. 总体策略：先锁契约，再谈实现

Wang 的目标是"同一门语言覆盖客户端 + 后端 + 热更"，这意味着同一份语义要被三条后端（解释器 / wang2cpp / wasm）实现。如果语义只存在于 `interp.rs` 里，第二、第三条后端只能靠逆向源码对齐，必然漂移。

因此本变更的核心决策：

> **以 `agent-rule/specs/**` 作为唯一语义源，解释器是当前参考实现，AOT/Wasm 是待对齐实现。**

推论：

- 每条需求必须绑定 `crates/wang-core/src/*.rs` 的实际位置，状态标签随实现变化更新。
- `docs/` 只能解释规格，不得定义规格。
- 差异测试（同一 `.wang` 在解释器与 AOT 下 stdout 逐字节比较）是未来 AOT 的**验收门槛**，不是"nice to have"。

## 2. 决策记录

### D1 — 状态三态，而不是"完成度百分比"

- 备选：0-100% 进度、或"alpha/beta/stable"。
- 选择：`[implemented] / [partial] / [planned]` 三态 + 强制写源码依据。
- 理由：百分比在语言项目里不可判定（"语法 80%"没有意义）；三态能直接回答"我现在能不能用"。`[partial]` 强制附带缺口，避免"基本可用"这种模糊表述掩盖 bug。

### D2 — `class` 作为一等语法，`struct` 保留为别名

- 备选 A：只有 `struct`（Go 风格），方法用独立 `fn (self)` 绑定。
- 备选 B：只有 `class`，抛弃 Go 用户的心智。
- 选择：`class` 与 `struct` 解析为同一 `StructDecl`，方法写在类体内，`self` 隐式。
- 理由：游戏行业用户来自 C#/Java/Lua，`class` + 方法体 + 隐式 `self` 的理解成本最低；Go 用户写 `struct` 也无需改变习惯。代价是 parser 需要接受两个关键字（已实现），而**不能**在同一文件里对二者做语义区分（避免"class 有继承、struct 没有"的分裂）。
- 后果：`class Box<T>` 这类类型参数**未实现**，因为 `parse_struct` 只接受 `name` + `{`；规格中明确标 `[planned]`，不做半吊子支持。

### D3 — 注解采用 Java 形态（`@a(k = v)`），而不是 Go 结构体标签

- 备选：Go 的 `` `json:"name"` `` 字符串标签。
- 选择：`@name` / `@name(k = v, ...)`，值限 int/float/string/bool，可标 class/field/fn/global。
- 理由：结构体标签是"字符串里塞 DSL"，无法嵌套、无法类型检查、只能标字段；注解可标**类型与函数**，这正是 `@component` / `@system(phase="update", order=10)` 需要的能力。`reflect.*` 已能读取（实机验证），是引擎运行时的地基。
- 代价：注解值不支持数组/嵌套对象；规格中标注，未来若需要可扩展为 `@a(tags = ["x"])`（`[planned]`）。

### D4 — 编辑器扩展零依赖、直接可装

- 备选：TypeScript + LSP 语言的完整工程（需要 npm install / esbuild）。
- 选择：纯声明式 `package.json` + TextMate grammar + `language-configuration.json`，无 `dependencies`、无构建步骤。
- 理由：当前没有 LSP，编译型扩展只会增加维护面；声明式扩展可以被 `vsce package` 直接打包，也可以复制目录即用。等 `tooling-lsp` 落地再引入 TS 工程。

### D5 — CI 的 fmt 先"非门禁"，clippy 先注释

- 事实：`cargo fmt --all --check` 当前失败（源码未 rustfmt 化），且本变更不允许改 `.rs`。
- 选择：fmt 步骤 `continue-on-error: true` + TODO 注释；clippy 整块注释。
- 理由：如果强行做门禁，CI 从第一天就全红，等于没有 CI。**门禁的价值在于"红了一定是回归"**。等源码格式化作为一个独立提交落地后，把 `continue-on-error` 去掉即可（`AGENTS.md` 已写清收紧条件）。
- 风险：可能长期停留非门禁 → 在 `PLAN.md` 车道 ⑯（工具链）里列为待办，并在 `tasks.md` 里保留未勾选项。

### D6 — 发布矩阵四目标、版本号单一来源

- 选择：`x86_64-unknown-linux-gnu`、`x86_64-pc-windows-msvc`、`aarch64-apple-darwin`、`x86_64-apple-darwin`；版本号从 `cargo metadata` 的 workspace version 提取。
- 理由：游戏开发者三条桌面平台都要；Apple Silicon 已是主力。单一版本源避免 `Cargo.toml` 与 `wang.toml` 版本不一致。
- 不做：codesign / notarize（需要 Apple 证书，`[planned]`）、musl 静态链接（`[planned]`）。

### D8 — 异步走"语法先行、语义同步"，不先做调度器（2026-12-06 追加）

- 背景：`go` 已能跑（1:1 线程），但线程模型在热更下不可控（协程栈跨模块版本无法安全替换）。
- 备选：直接上 Future 状态机 + 调度器；或先落语法。
- 选择：v0.1 只落 `async fn` / `await` 的**语法与同步语义**（`await` 当前同步求值），状态机与调度器标 `[planned]`。
- 理由：热更友好要求"异步状态不跨模块版本"，必须先定语法与编译期状态机形状，再定调度；先做线程池调度会把不可热更的运行时语义固化。
- 后果：v0.1 的 `await` **不是并发手段**，文档必须写清；并发仍用 `go`。参照 C# ETTask 的池化与 Rust Future 的零分配目标，但**不引入 GC 依赖**。
- 落地状态（截至 2026-12-06 22:10 构建实测）：语法 + 同步求值 `[implemented]`（`wang run examples\async.wang` → `async/await ok`）；状态机/调度器 `[planned]`。

### D9 — 内存模型目标"尽可能无 GC"，引用计数仅过渡

- 现状：`Value` 全为 `Rc<RefCell<..>>`（`value.rs`），循环引用泄漏。
- 选择：长期走值类型 + 所有权/借用 + 显式堆/arena；`Rc` 作为过渡实现保留，不对外称"GC 已完成"。
- 理由：游戏后端热更需要可预测的内存行为（模块卸载即整块释放），引用计数无法保证；tracing GC 会带来停顿与热更时的对象图扫描成本。
- 后果：`gc-memory` 规格降级为"过渡实现 + 已知泄漏"，新增 `ownership-memory` 承载目标模型；任何文档不得出现"tracing GC / 自动回收全部对象"。

### D10 — 交付两形态：原生二进制 与 `.wanglib`

- 选择：`build-bin` 产出原生二进制（AOT，已打通）；`build-lib` 产出 `.wanglib`（业务模块热更、解释执行）；`build` 保留 `--target native|wasm` 分流（`--target wasm` 已可产出 web bundle）。三者均在 `wang --help` 中可见（截至 2026-12-06 22:10 实测）。
- 热更语义：**卸载旧模块 + 装载新模块，新代码完全接管**；不做 C# partial 式局部替换，不存在新旧同名类型共存。
- 理由：C# 的 partial/热重载历史证明"新旧代码共存"是状态不一致的主要来源；整模块替换把 ABI 兼容性收敛到"模块边界 + 版本校验"，可判定、可拒绝装载。
- 后果：需要模块 ABI 版本与注解元数据区；装载失败必须拒绝并保留旧模块（`reload rejected` 已实现）；ABI 版本与校验和仍 `[planned]`。

### D7 — 包管理用 Git tag，不自建 registry

- 已实现：`[dependencies]` 的 `git` + `tag`/`branch`/`path`，浅克隆到 `WANG_HOME/pkg`，`wang.lock` 记录 commit。
- 理由：游戏团队通常已有私有 Git；建 registry 需要鉴权、CDN、镜像，收益远低于成本。
- 已知风险：tag 可被移动 → `wang.lock` 的 `commit` 字段是唯一真实 pin；未来需要"tag 漂移检测"（`[planned]`，见 `package-registry-git` 规格）。

## 3. 文档结构为什么这样切

| 文件 | 读者 | 回答的问题 |
|---|---|---|
| `README.md` | 第一次来的人 | 这是什么、能不能用、怎么跑起来 |
| `PLAN.md` | 项目负责人 / 并行开发者 | 现在在哪、下一步做什么、16 路怎么分工 |
| `AGENTS.md` | AI/人类贡献者 | 改代码前必须做什么、门禁是什么 |
| `agent-rule/**` | 实现者 | 必须成立的行为是什么（可验收） |
| `docs/**` | 使用者 | 怎么用、边界在哪 |

刻意避免：`README` 写路线图细节（会过期）、`docs` 写验收标准（会和 spec 抢权威）、`PLAN` 写语言语义（会漂移）。

## 4. 与并行开发（16 车道）的接口

本变更产出的文件是并行开发的**共享只读基线**：

- `agent-rule/specs/**` 与 `docs/**`：任何人都可读，改动须走 change 提案。
- `AGENTS.md`：文件所有权表的权威来源。
- 公共契约文件（`ast.rs` / `parser.rs` / `checker.rs` / `builtins.rs` / `manifest.rs`）**不参与并行直改**，只能串行变更或先提 spec change——这是 16 路并行不互相踩踏的前提。

## 5. 未解决的开放问题

| # | 问题 | 当前处理 |
|---|---|---|
| Q1 | class 方法参数类型丢失的根因（checker 作用域 vs 元数据键） | 规格标 `[partial]`，交 `v0-2-checker-fix` 变更；文档给出规避写法 |
| Q2 | 注解值是否需要数组/嵌套 | 暂不支持，规格标注扩展点 |
| Q3 | wasm 走"解释器编 wasm"还是"wang2cpp + emscripten" | 两条路线并列，取舍表写入 `wasm-target` 规格，待 v0.5 决策 |
| Q4 | 协程调度模型（M:N / 单线程协作） | `coroutines` 规格给方案与取舍，不锁定实现 |
| Q5 | 循环引用回收方案（弱引用 / 标记清除 / trial deletion） | `gc-memory` 规格给取舍表，v0.8 前决策 |
