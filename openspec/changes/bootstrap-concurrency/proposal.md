## Why
现有自举产物无法执行同步和通道测试，解释器 TrySend 会阻塞，C++ TrySend 未真正入队。
## What Changes
补齐任务、通道、取消和同步包自举，统一 TrySend 的行为，增加实际并发验收。
## Capabilities
### Modified Capabilities
- selfhost-subset: 具名任务、同步、通道及运行时裁剪
- coroutines: 保证 TrySend 原子入队且不等待
- parity: 修复种子编译暴露的集合谓词跨调用布尔 ABI
## Impact
自举源码、VM 与 C++ 发送路径、现有测试及门禁；没有外部依赖。
