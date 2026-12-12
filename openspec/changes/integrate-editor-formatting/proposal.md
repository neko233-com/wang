# Proposal
## Why
Wang 已有格式化器，但编辑器只提供 VS Code 高亮，插件版本和语法易落后于编译器。

## What Changes
- 优先支持 Rider，同时支持 IntelliJ IDEA、OpenIDEA 和 VS Code。
- 共用 Wang 格式化实现；自动打包并随 Wang 版本校验，不代为发布。

## Capabilities
### Modified Capabilities
- `tooling-lsp`：扩展 R3，增加跨编辑器集成与构建契约。

## Impact
限 editors、文档、测试、插件工作流和发布草稿附件。无语言、运行时或现有 CLI 行为更改。

追加：独立维护四个 Git 子模块；共享单文档符号分析、导航、引用、高亮及受限重命名，提供 TypeScript 网页 API。
