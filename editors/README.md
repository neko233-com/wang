# Wang 编辑器支持

Wang 语言在各编辑器/IDE 中的语法高亮与语言集成状态。语法事实基线见 `../docs/language-reference.md`。

## 状态总览

| 编辑器 / IDE | 语法高亮 | LSP / 补全 | 状态 | 目录 |
|---|---|---|---|---|
| VS Code | 已交付（TextMate grammar） | 无（LSP 规划中） | [implemented] | [vscode/](./vscode/) |
| Neovim（Tree-sitter / vim-lsp） | 规划中 | 规划中 | [planned] | — |
| JetBrains IDE（IntelliJ 系） | 规划中 | 规划中 | [planned] | — |
| Vim（Vim syntax） | 规划中 | 规划中 | [planned] | — |

## 说明

- 当前仅交付 VS Code 扩展：[vscode/package.json](./vscode/package.json)、[vscode/syntaxes/wang.tmLanguage.json](./vscode/syntaxes/wang.tmLanguage.json)，安装与打包方式见 [vscode/README.md](./vscode/README.md)。
- LSP（语法服务器）整体处于规划中，所有编辑器均未提供补全、跳转定义与实时诊断。
- 语言语法与类型定义以 `../docs/language-reference.md` 为准；规划条目见 `../docs/roadmap.md`。
