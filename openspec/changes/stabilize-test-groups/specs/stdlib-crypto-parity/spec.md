## ADDED Requirements

### Requirement: C11-hash-boundary — 尾块填充
native SHA-1 和 SHA-256 MUST 保留长度模 64 为 56 至 63 的最后一块中的有效数据和填充起始位。

#### Scenario: 两个填充块
- **WHEN** 测试 55、56、63、64、119、120、127、128 字节消息
- **THEN** 两种摘要同独立参考实现逐字节相同。
