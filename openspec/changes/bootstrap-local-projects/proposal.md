## Why
当前自举编译器无法读取项目清单，真实 cache 和 guava 的集合原语也缺失。
## What Changes
以纯 Wang 解析离线清单、隔离包作用域、施加模块策略，实现库检查与必要集合原语，用项目清单驱动三代重建。
## Capabilities
### Modified Capabilities
- selfhost-subset: 离线工程、模块策略和独立库消费。
- aot-wang2cpp: 修正 Windows 原生 UTF-8 排序，避免将中文清单误判为控制字符。
## Impact
变更 Windows 原生比较和自举工具、门禁、测试和文档；不更改 Rust CLI 协议或依赖仓库。
