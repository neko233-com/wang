## Why
实际自编译在 fs 失败；前端与后端本身还依赖引用类型、容器和字符串。需要验证生成的程序确实能代替种子。
## What Changes
加入所需语言和按需宿主接口，实现子集编译器多代自编译门禁。
## Capabilities
### Modified Capabilities
- selfhost-subset: 跨模块对象与集合、受限宿主接口、子集编译器自编译。
## Impact
仅 selfhost、测试、门禁、手册；不改变 Rust 语义，不将子集自举称为整个 Wang 工具链自举。
