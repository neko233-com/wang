## Why
自举前端仍缺指针、外部调用及所有权表达能力，阻止编译现有应用和原始测试。
## What Changes
- 引入受类型约束的底层操作、资源跟踪和作用域清理，按可达性生成 C 支持代码。
## Capabilities
### New Capabilities
### Modified Capabilities
- `selfhost-subset`: 补足指针、外部声明与资源生命周期。
## Impact
影响 selfhost 前端、独立 C11 后端与未来集中门禁，不修改已有 VM 语义。
