# tooling-lsp — CLI、编辑器扩展、诊断、LSP 与格式化

## Purpose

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
| R5-formatter | `wang format` 格式化 | [implemented] |
| R6-editor-packages | Rider / IDEA、OpenIDEA、VS Code 插件与版本同步 | [partial] |
| R7-editor-symbols | 单文档导航、引用、局部重命名 | [partial] |

---

## Requirements

### Requirement: R1-cli-commands — CLI 子命令全表与状态 [implemented] 为主

CLI 基于 clap 派生，MUST 提供以下子命令：

#### Scenario: R1-cli-commands 场景
- **Given** 从 workspace 版本 `1.0.0` 构建的 CLI，**When** 执行 `wang version`，**Then** stdout 为 `wang 1.0.0`，退出码 0；版本取自 `CARGO_PKG_VERSION`，不硬编码。
- **Given** `examples\hello.wang`，**When** 执行 `wang check examples\hello.wang`，**Then** stdout 形如 `ok: 1 module(s), ...`，退出码 0。
- **Given** 执行 `wang run examples\hello.wang`，**When** 运行，**Then** stdout 含 `hello wang, total = 10`。
- **Given** 执行 `wang build examples\interface.wang --target wasm -o build\wasm-out`，**When** 打包，**Then** 生成 `index.html` / `wang_wasm.wasm` / `bundle.json`，`node tests\wasm_smoke.mjs` 通过。

**R1-cli-commands 约束与验证依据**

| 子命令 | 参数 | 状态 | 依据 |
|---|---|---|---|
| `wang run [PATH]` | `-w/--watch`、`-- args...` | [implemented] | `cmd_run` 解释器执行；watch 进程内重载 |
| `wang check [PATH]` | — | [implemented] | `cmd_check`，打印 module/function/struct 计数 |
| `wang build-bin [PATH]` | `-o`、`--mode server\|app`、`--runtime PATH` | [implemented] | `cmd_build_bin`；复制运行时并追加 `.wanglib` + trailer，不调用 wang2cpp / C++ 编译器（见 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md) R7） |
| `wang build-cpp [PATH]` | `-o`、`--emit-cpp`、`--mode server\|app` | [implemented] | `cmd_build` 的 native 路径；wang2cpp 生成 C++ 并调用宿主编译器（见 [`../build-profiles/spec.md`](../build-profiles/spec.md)） |
| `wang build-lib [PATH]` | `-o`、`--target server\|android\|ios` | [implemented] | `cmd_build_lib` → `wanglib::pack_for` 产出带 target 头的 `.wanglib` 源码归档（非二进制），可被 `wang run` 装载（见 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md) R2/R3） |
| `wang build [PATH]` | `--target native\|wasm`、`-o`、`--emit-cpp`、`--mode server\|app\|lib` | 兼容入口；native/wasm 均 [implemented] | 分流 `codegen::build_native_mode` / `wasm_bundle::build_wasm`；`--mode lib` 等价 `build-lib`（见 [`../build-profiles/spec.md`](../build-profiles/spec.md)） |
| `wang test [PATH] [FILTER]` | `-j/--jobs`（默认 4）、`-v` | [partial] | 见 testing-runner R1–R4 |
| `wang task [NAME]` | `--list`、`-- args` | [partial] | 见 task-runner R1–R6 |
| `wang new PATH` | `--lib` | [implemented] | `cmd_new` 生成 `wang.toml`、`src/`、`.gitignore` |
| `wang get [PATH]` | — | [implemented] | 解析依赖并写 `wang.lock` |
| `wang add NAME` | `--git`、`--tag`、`--path`、`--project` | [implemented] | 写 `[dependencies]` |
| `wang clean [PATH]` | — | [implemented] | 删除 `build/`、`dist/` |
| `wang format [PATH]` | `--check` | [implemented] | 见 R5；命令名 MUST 为 `format`，禁止 `fmt` |
| `wang docker init\|build\|run` | `--runtime`、`--tag`、`--` | [partial] | init 实测；build/run 已接线，本机无 Docker 未实机 |
| `wang pprof [PATH]` | `--top N`、`--json` | [implemented] | 解释器函数级 inclusive wall time；见 [`../profiler/spec.md`](../profiler/spec.md) |
| `wang analysis [PATH]` | `--serve`、`--addr`、`--idle-timeout`、`--top`、`--json` | [implemented]（解释器） | 堆/栈/性能/错误一体报告与 NDJSON 端点；见 [`../runtime-analysis/spec.md`](../runtime-analysis/spec.md) |
| `wang version` | — | [implemented] | 输出 `wang {CARGO_PKG_VERSION}` |

- 依据：`crates/wang-cli/src/main.rs::Command` 枚举与各 `cmd_*` 函数
- 约束 1：编译失败时 CLI MUST 先渲染诊断，再以退出码 1 结束；`main` 中非 0 返回码直接 `exit(code)`。
- 约束 2：`PATH` 缺省为 `.`；仓库根非 Wang 包时 `check .` 失败（见 [`../language-core/spec.md`](../language-core/spec.md) R1），示例命令 MUST 用文件路径或包目录。
- 约束 3：Windows 上调用 `cl` / `cmd` 前 MUST 去掉 `\\?\` canonicalize 前缀；`/Fo` 参数 MUST 是完整文件名，不得以反斜杠结尾。macOS / Linux 使用 `CXX` 指定的 C++ 编译器。交叉编译宿主 MUST 用 Rust musl 目标。

### Requirement: R2-diagnostics — 诊断渲染契约 [implemented]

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

#### Scenario: R2-diagnostics 场景
- **Given** 一行源码内触发类型错误，**When** `wang check` 输出，**Then** stderr 含 `error:`、`-->` 路径行列、源码行与 `^` 指示。
- **Given** 无位置的纯消息诊断，**When** 渲染，**Then** 不出现 `-->` 行与 caret 行。

### Requirement: R3-editor-extension — VSCode 高亮与语言配置 [implemented]

`editors/vscode` MUST 提供 VSCode 扩展 `wang-lang`：注册语言 id `wang`、扩展名 `.wang`、TextMate 语法 `syntaxes/wang.tmLanguage.json`（`source.wang`）与 `language-configuration.json`；当前 MUST NOT 包含语言服务器客户端贡献。

- 依据：`editors/vscode/package.json`（`contributes.languages` / `contributes.grammars`）、`language-configuration.json`、`syntaxes/wang.tmLanguage.json`
- 约束 1：可信工作区整篇格式化优先调用 R5 CLI，未配置且找不到 CLI 时复用内嵌 R5 实现。单文档导航见 R7；无 LSP、语义补全或实时诊断。
- 约束 2：语法高亮词表与 lexer 关键字集的对齐属维护项，不随类型检查结果更新。

#### Scenario: R3-editor-extension 场景
- **Given** 在 VSCode 安装该扩展并打开 `.wang` 文件，**When** 编辑器识别语言，**Then** 按 TextMate 语法着色；不启动任何 LSP 进程。

### Requirement: R4-lsp — LSP 语言服务器 [planned]

目标契约：语言服务器 SHALL 复用 `driver::build` 产出的 `CheckedProject` 元数据，实现最小 LSP 集合：`initialize`、发布诊断、跳转定义、基础补全。

- 依据：当前仓库无 LSP 依赖、无服务器入口；`checker.rs::CheckedProject` 已含 resolutions、reflection、modules 元数据可供复用
- 约束 1：诊断 MUST 复用 R2 的诊断模型与 `source.rs` 行号映射，不另造格式。
- 约束 2：跳转定义的目标定位 MUST 来自检查期解析结果（resolutions / MetaFn / MetaType 键）；无解析结果时返回空响应而非猜测。
- 约束 3：补全初始集合为关键字、当前包声明项与内置命名空间；语义补全（字段链、方法）随类型元数据成熟度分阶段开放。
- 约束 4：服务器进程模型、与 `wang` CLI 的二进制拆分、单文件/包级加载范围在 changes 设计中定稿。

#### Scenario: R4-lsp 场景（目标，当前不成立）
- **Given** 编辑器打开包目录，**When** LSP `initialize` 完成并加载项目，**Then** 诊断通过 `publishDiagnostics` 推送；对已解析标识符触发跳转定义可定位到声明位置。
- **Given** 输入 `json.`，**When** 目标服务器补全，**Then** 候选含 `parse/stringify/pretty` 等内置函数（当前无此能力）。

### Requirement: R5-formatter — `wang format` 格式化 [implemented]

SHALL 提供 `wang format [PATH]` 按固定风格格式化 `.wang` 源文件；目录递归，跳过 `build` / `dist` / `target` / `.git` / `.deploy`。命令名 MUST 是 `format`，禁止 `fmt` 缩写。

#### Scenario: R5-formatter 场景
- **Given** 缩进错误的 `.wang` 文件，**When** 执行 `wang format file.wang`，**Then** 文件按 4 空格缩进重写，字符串、原始字符串与注释原样保留。
- **Given** 含多行 `r#"..."#` 的文件，**When** 执行 `wang format`，**Then** 字面量内部每行字节不变，运行输出前后一致。
- **Given** 语法错误文件 `let a = ;`，**When** 执行 `wang format`，**Then** 输出 `refusing to format unparsable source`，退出码非 0，文件内容不变。
- **Given** 已格式化目录，**When** 执行 `wang format . --check`，**Then** 输出 `0 formatted` 并以 0 退出。

**R5-formatter 约束与验证依据**

- 依据：`crates/wang-core/src/formatter.rs::format_source`；`main.rs::cmd_format`
- 约束 1：格式化只调整空白、缩进（4 空格）与连续空行，不改表达式、注释内容、字符串内容与 import 顺序。
- 约束 2：`--check` 只报告不写；存在需要格式化的文件时返回失败退出码。
- 约束 3：字符串、原始字符串、行注释、块注释中的 `{}` 不计入缩进层级；以多行字符串 / 原始字符串 / 块注释开头的行逐字节保留，不做 trim 或重缩进。
- 约束 4：写回前必须经 `validate_syntax` 解析；解析失败拒绝格式化并返回非 0，文件不得被改写。格式化结果也必须再次解析通过才允许写回。
- 约束 5：保留原文件行尾（LF / CRLF），不得把 CRLF 全局归一化，避免改变多行原始字符串内容。

### Requirement: R6-editor-packages — 多编辑器插件 [partial]

插件 SHALL 优先支持 Rider，并为 IntelliJ IDEA、OpenIDEA、VS Code 提供各宿主可识别的包。格式化 MUST 遵循 R5，不得在失败或结果过期时覆盖编辑。构建 MUST 统一使用 Wang 工作区版本，遵循 distribution R7，不自动公开发布。

#### Scenario: 本地构建
- **Given** 所需 SDK，**When** 打包成功，**Then** 生成 JetBrains ZIP、OpenIDEA 独立包、VSIX 和匹配 JetBrains 包的更新索引。

#### Scenario: 无效输入
- **Given** 不可解析的源码，**When** 请求格式化，**Then** 保留原文并报告错误。

### Requirement: R7-editor-symbols — 单文档符号服务 [partial]

Wang MUST 通过共享 AST 分析为 Rider / IDEA、VS Code、OpenIDEA 与 TypeScript 提供单文档符号查询。位置为零基 UTF-16 偏移。重命名仅允许局部、参数、循环变量，必须解析插值并保护作用域、同名遮蔽和冲突。无效输入或未知接收者不得猜测跳转。跨模块索引、完整 LSP 和项目级重构为 [planned]。

#### Scenario: 编辑器符号协议
- **Given** 以 stdin 传入合法源码，**When** 运行 `wang editor --offset N`，**Then** 输出由制表符分隔的种类、名称、声明与引用 UTF-16 起点，找不到则报错。不执行源码，不装载依赖。

#### Scenario: 重命名
- **Given** 存在两个同名局部变量的不同作用域，**When** 使用 `--rename NAME` 检查候选名，**Then** 成功只返回当前符号位置，保留其他作用域、注释和普通字符串，非法或已占用名称返回非零。
