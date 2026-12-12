# Design
## Context
CLI 只接受路径；未保存的缓冲区才是格式化输入。OpenIDEA 是独立宿主，不能加载 IntelliJ ZIP。

## Goals / Non-Goals
统一格式与版本，不引入 LSP、自动签名或市场凭据。

## Decisions
- Rider / IDEA 和 VS Code 共享 TextMate，用独立临时文件运行 CLI；异步返回时检查文档版本。JetBrains 使用独立 Tools 动作，不劫持其他语言的 Reformat Code。
- OpenIDEA 单独声明语言，使用其插件 API，不能将 VSIX 或 JetBrains 包改名冒充。
- 工作区版本来自 Cargo；自动构建与发布分离。跟踪稳定 Rider SDK，发布草稿同时生成 JetBrains 更新索引。

## Risks / Trade-offs
最新 SDK 可能破坏兼容；CI 失败须人工修复。索引只有公开托管后才能供用户订阅；安装与自动更新受宿主设置约束。

统一在 wang-core 以 AST 作用域绑定标识符，UTF-16 对接宿主。Rider 调用 CLI，OpenIDEA 和 TypeScript 分别构建独立 Wasm 客户端；VS Code 复用 TS 客户端。四个编辑器仓库置于 editors 下，与外部 Wang libraries 分开。
