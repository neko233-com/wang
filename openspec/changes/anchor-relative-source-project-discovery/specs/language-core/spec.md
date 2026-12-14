## MODIFIED Requirements

### Requirement: R1-file — 源文件与编码 [implemented]

Wang 源文件 MUST 使用扩展名 `.wang`，内容 MUST 为 UTF-8 文本，单文件 MAY 独立运行。

- 依据：`crates/wang-core/src/manifest.rs`（`Project::discover` 单文件模式）、`source.rs`
- 约束：直接指定文件时，入口仍是该文件；继承最近的上级清单（含所在目录），仅在未发现清单的独立文件模式下用文件名 stem 作为包名；无 `main` 时报错而非静默成功。

#### Scenario: R1-file 场景
- **Given** 文件 `examples/hello.wang` 存在且含 `fn main()`，**When** 执行 `wang run examples/hello.wang`，**Then** 退出码 0 且 stdout 含 `hello wang, total = 10`。
- **Given** 目录 `D` 内有 `.wang` 文件但无 `wang.toml` 也无 `src/main.wang`，**When** 执行 `wang check D`，**Then** 退出码非 0，stderr 含 `is not a Wang package: missing wang.toml or src/main.wang`。
