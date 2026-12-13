## Why
自举目录只能解析和解释子集，没有可供编译的类型信息，无法从 Wang 代码独立生成程序。
## What Changes
扩展自举 AST，按模块索引声明，构建静态检查与可输出的有类型中间表示，新增 Wang 编写的 C 生成器和实机验证。
## Capabilities
### Modified Capabilities
- selfhost-subset: 支持前向声明、调用检查、结构化控制流与独立代码生成。
## Impact
仅 selfhost、回归、规格和文档。无宿主 Rust 语法变更。独立编译程序不是编译器重建。
