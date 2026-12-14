## Why
AI 需要直接处理整段管道而非把数据拼进脚本。现有向量和 Go 单项基准不能描述跨平台脚本行为。
## What Changes
扩展测试语料，补齐原生与容器验证入口、脚本数据输入及可核验的四语言对照图。
## Capabilities
### Modified Capabilities
- testing-runner: 扩展门禁与基准
- tooling-lsp: 脚本标准输入
## Impact
CLI、driver、parser/script、formatter、测试生成器、CI、文档。保留普通模块和原有脚本调用。
