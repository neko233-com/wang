## Why
逐文件自举调查中全局变量、日志与数学仍被拒绝。需要真实初始化、日志输出与严格的编译器自重建，而非替换样例。
## What Changes
- 编译模块声明、指数数值、无符号文本和日志，补充隔离测试、裁剪与跨平台门禁。
## Capabilities
### New Capabilities
### Modified Capabilities
- `selfhost-subset`: 扩展模块状态、数值和日志的自举边界。
- `testing-runner`: 区分后端 Mock 实现与不支持时的硬失败；接口替身按实际类动态分派。
## Impact
仅涉及 selfhost、门禁、文档和测试；不引入日志依赖或改变 VM。
