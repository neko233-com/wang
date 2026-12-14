## ADDED Requirements

### Requirement: H3-priority — 无快照堆顶优先级

`PriorityQueue.priority_or(fallback: int64) -> int64` MUST 在非空时返回当前堆顶的原始优先级，仅在空队列返回调用方的 fallback。它不能构造 Item 快照、弹出节点或改变堆序。不得为缺项保留任何整数：fallback 也可能是实际优先级，需要区分时仍使用 peek().ok。

#### Scenario: 空队列、极值和稳定顺序
- **WHEN** 空最小堆与最大堆请求不同的 fallback，随后插入含 int64 极值的节点，重复读取、调优先级并出队
- **THEN** 仅空时使用 fallback，取值和顺序与旧 peek、pop 一致；已交付快照不可被后续读取改写。
