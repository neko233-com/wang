## Why
自举工具依赖最小只读桥，无法执行独立的文件、进程及泛型集合测试。
## What Changes
让三代编译器用官方宿主包重建自己；按实际使用选择文件、流、系统、子进程实现，扩展只读集合和赋值。
## Capabilities
### Modified Capabilities
- selfhost-subset: 真实 fs/io/os 源码、主机边界、集合契约、泛型实例及赋值。
## Impact
Wang 自举前端、C11 后端、原始包测试及隔离重建。无第三方依赖。
