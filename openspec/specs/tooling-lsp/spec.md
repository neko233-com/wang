# tooling-lsp — CLI、编辑器扩展、诊断、LSP 与格式化

> 范围：`wang` 命令行子命令、诊断输出契约、VSCode 扩展现状、语言服务器目标契约与格式化规划。
> 不含：测试运行器内部行为（见 [`../testing-runner/spec.md`](../testing-runner/spec.md)）、任务运行器内部行为（见 [`../task-runner/spec.md`](../task-runner/spec.md)）、AOT 生成细节（见 [`../aot-wang2cpp/spec.md`](../aot-wang2cpp/spec.md)）。
> 实现：`crates/wang-cli/src/main.rs`、`crates/wang-core/src/source.rs`、`editors/vscode/`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-cli-commands | CLI 子命令全表与状态 | [implemented] 为主；build/test/task [partial] |
| R2-diagnostics | 诊断渲染契约 | [implemented] |
| R3-editor-extension | VSCode 高亮与语言配置 | [implemented] |
| R4-lsp | LSP 语言服务器 | [planned] |
| R5-formatter | `wang fmt` 格式化 | [planned] |

---

### R1-cli-commands — CLI 子命令全表与状态 [implemented] 为主

CLI 基于 clap 派生，MUST 提供以下 12 个子命令：

| 子命令 | 参数 | 状态 | 依据 |
|---|---|---|---|
| `wang run [PATH]` | `-w/--watch`、`-- args...` | [implemented] | `cmd_run` 解释器执行；watch 进程内重载 |
| `wang check [PATH]` | — | [implemented] | `cmd_check`，打印 module/function/struct 计数 |
| `wang build-bin [PATH]` | `-o`、`--emit-cpp` | [implemented] | 等价 `build --target native`；`codegen.rs` 生成 C++ 并调编译器，产出原生可执行文件（见 [`../aot-wang2cpp/spec.md`](../aot-wang2cpp/spec.md)） |
| `wang build-lib [PATH]` | `-o` | [implemented]（截至 2026-12-06 22:10 构建实测） | `cmd_build_lib` → `wanglib::pack` 产出 `.wanglib` 源码归档（非二进制），可被 `wang run` 装载（见 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md) R2/R3） |
| `wang build [PATH]` | `--target native\|wasm`、`-o`、`--emit-cpp` | 兼容入口；native/wasm 均 [implemented] | 分流 `codegen::build_native` / `wasm_bundle::build_wasm`；`--target native` 等价 `build-bin`；wasm 产物为 `index.html` / `wang_wasm.wasm` / `bundle.json` |
| `wang test [PATH] [FILTER]` | `-j/--jobs`（默认 4）、`-v` | [partial] | 见 testing-runner R1–R4 |
| `wang task [NAME]` | `--list`、`-- args` | [partial] | 见 task-runner R1–R6 |
| `wang new PATH` | `--lib` | [implemented] | `cmd_new` 生成 `wang.toml`、`src/`、`.gitignore` |
| `wang get [PATH]` | — | [implemented] | 解析依赖并写 `wang.lock` |
| `wang add NAME` | `--git`、`--tag`、`--path`、`--project` | [implemented] | 写 `[dependencies]` |
| `wang clean [PATH]` | — | [implemented] | 删除 `build/`、`dist/` |
| `wang version` | — | [implemented] | 输出 `wang {CARGO_PKG_VERSION}` |

- 依据：`crates/wang-cli/src/main.rs::Command` 枚举与各 `cmd_*` 函数
- 约束 1：编译失败时 CLI MUST 先渲染诊断，再以退出码 1 结束；`main` 中非 0 返回码直接 `exit(code)`。
- 约束 2：`PATH` 缺省为 `.`；仓库根非 Wang 包时 `check .` 失败（见 [`../language-core/spec.md`](../language-core/spec.md) R1），示例命令 MUST 用文件路径或包目录。
- 约束 3：当前 crate 在 `codegen.rs:580` 有一处类型不匹配编译错误，`build` 的 native 路径未在该源码状态下复验。

#### 场景
- **Given** 已构建二进制，**When** 执行 `wang version`，**Then** stdout 为 `wang 0.1.0`，退出码 0。
- **Given** `examples\hello.wang`，**When** 执行 `wang check examples\hello.wang`，**Then** stdout 形如 `ok: 1 module(s), ...`，退出码 0。
- **Given** 执行 `wang run examples\hello.wang`，**When** 运行，**Then** stdout 含 `hello wang, total = 10`。
- **Given** 执行 `wang build pkg --target wasm`，**When** 到达 wasm 打包分支，**Then** 诊断含 `wasm packaging is not implemented yet`。

### R2-diagnostics — 诊断渲染契约 [implemented]

诊断 MUST 由 `render_diagnostics` 逐帧渲染，格式固定为：

```
{error|warning}: {message}
  --> {file}:{line}:{col}
{gutter} |
{gutter} | {source line}
{pad} | {caret}
  = note: {note}
```

- 依据：`crates/wang-core/src/source.rs::Diagnostic::render`、`render_diagnostics`
- 约束 1：行列按 1-based；span 宽度按字符数计算，至少 1 个 `^`；无文件/span 的诊断（`error_plain`）只渲染首行。
- 约束 2：note 行以 `  = note: ` 前缀追加，运行期错误 MUST 附调用栈 note（见 [`../interpreter/spec.md`](../interpreter/spec.md) R4）。
- 约束 3：CLI 与测试运行器 MUST 复用同一渲染函数，不允许各自拼诊断文本。

#### 场景
- **Given** 一行源码内触发类型错误，**When** `wang check` 输出，**Then** stderr 含 `error:`、`-->` 路径行列、源码行与 `^` 指示。
- **Given** 无位置的纯消息诊断，**When** 渲染，**Then** 不出现 `-->` 行与 caret 行。

### R3-editor-extension — VSCode 高亮与语言配置 [implemented]

`editors/vscode` MUST 提供 VSCode 扩展 `wang-lang`：注册语言 id `wang`、扩展名 `.wang`、TextMate 语法 `syntaxes/wang.tmLanguage.json`（`source.wang`）与 `language-configuration.json`；当前 MUST NOT 包含语言服务器客户端贡献。

- 依据：`editors/vscode/package.json`（`contributes.languages` / `contributes.grammars`）、`language-configuration.json`、`syntaxes/wang.tmLanguage.json`
- 约束 1：扩展仅提供高亮、括号/缩进/注释等文本配置；跳转、补全、诊断联动当前不可用。
- 约束 2：语法高亮词表与 lexer 关键字集的对齐属维护项，不随类型检查结果更新。

#### 场景
- **Given** 在 VSCode 安装该扩展并打开 `.wang` 文件，**When** 编辑器识别语言，**Then** 按 TextMate 语法着色；不启动任何 LSP 进程。

### R4-lsp — LSP 语言服务器 [planned]

目标契约：语言服务器 SHALL 复用 `driver::build` 产出的 `CheckedProject` 元数据，实现最小 LSP 集合：`initialize`、发布诊断、跳转定义、基础补全。

- 依据：当前仓库无 LSP 依赖、无服务器入口；`checker.rs::CheckedProject` 已含 resolutions、reflection、modules 元数据可供复用
- 约束 1：诊断 MUST 复用 R2 的诊断模型与 `source.rs` 行号映射，不另造格式。
- 约束 2：跳转定义的目标定位 MUST 来自检查期解析结果（resolutions / MetaFn / MetaType 键）；无解析结果时返回空响应而非猜测。
- 约束 3：补全初始集合为关键字、当前包声明项与内置命名空间；语义补全（字段链、方法）随类型元数据成熟度分阶段开放。
- 约束 4：服务器进程模型、与 `wang` CLI 的二进制拆分、单文件/包级加载范围在 changes 设计中定稿。

#### 场景（目标，当前不成立）
- **Given** 编辑器打开包目录，**When** LSP `initialize` 完成并加载项目，**Then** 诊断通过 `publishDiagnostics` 推送；对已解析标识符触发跳转定义可定位到声明位置。
- **Given** 输入 `json.`，**When** 目标服务器补全，**Then** 候选含 `parse/stringify/pretty` 等内置函数（当前无此能力）。

### R5-formatter — `wang fmt` 格式化 [planned]

目标契约：SHALL 提供 `wang fmt [PATH]` 按固定风格格式化 `.wang` 源文件；当前 Rust 侧 `cargo fmt --all --check` 失败（源码未 rustfmt 化），不能作为格式化门禁。

- 依据：`main.rs` 无 `fmt` 子命令；`project.md` 第 6 节记录 `cargo fmt --all --check` 当前失败
- 约束 1：格式化 MUST 只调整空白、缩进与排版，不改语义；换行/缩进规则在 changes 中定稿。
- 约束 2：在 `wang fmt` 落地前，CI MUST NOT 把 Rust `cargo fmt` 检查当作 Wang 源码门禁。
- 约束 3：格式化器输入必须通过完整解析；解析失败时 MUST 报诊断并保持原文件不变。

#### 场景（目标，当前不成立）
- **Given** 排版混乱的 `.wang` 文件，**When** 执行目标 `wang fmt`，**Then** 文件按固定风格重排且语义不变；解析失败时文件不被改写。
