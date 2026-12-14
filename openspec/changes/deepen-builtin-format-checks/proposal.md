## Why
内置包示例多为单个成功路径，格式器按布尔状态处理块注释，与词法器的嵌套注释不一致。
## What Changes
扩展包级用例、Rust 回归及格式化一致性检查，修复多行状态。
## Capabilities
### Modified Capabilities
- testing-runner: 包级向量
- tooling-lsp: 格式化保真
- stdlib-fs: 依据对拍结果补齐 native 路径、块读取限制
## Impact
测试、格式化器、原生运行时、文档及门禁。
