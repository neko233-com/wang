# Proposal
## Why
Net 与 Sys.Server 阻塞自举网络测试及独立协议库。
## What Changes
实现类型检查、C11 运行时选择、回环和自举门禁。
## Capabilities
### Modified Capabilities
- selfhost-subset: 增加套接字与帧服务。
## Impact
仅自举工具和回归，不改 Wang API 或外部库源码。
