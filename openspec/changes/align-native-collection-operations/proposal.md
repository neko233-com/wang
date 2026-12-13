## Why
实际缓存用例触发 Map.Clear 不支持；GetOr 忽略默认值，环形队列扩容位置错误。
## What Changes
按解释器语义补齐原生操作、值快照与数值槽。修复 wang2cpp 的 Set.Values 返回原容器。
## Capabilities
### Modified Capabilities
- language-core: 现有集合 API 跨后端行为。
## Impact
原生运行时与代码生成、C++ 运行时、严格测试和文档。无新语法。
