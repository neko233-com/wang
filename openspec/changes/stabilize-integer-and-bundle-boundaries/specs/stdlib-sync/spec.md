## ADDED Requirements

### Requirement: R9-barrier-rounds — 可复用屏障
解释器与 Windows x64 native MUST 在同一临界区登记到达者与轮次，只有本轮人数凑齐才放行。超时者必须撤销自己的登记，已完成轮次的通知不得放行下一轮。

#### Scenario: 连续超时后重新会合
- **WHEN** 两人屏障中同一任务单独执行两次零超时等待，随后两个任务一起等待
- **THEN** 前两次均返回 -1；随后双方均返回 0。

#### Scenario: 跨轮次复用
- **WHEN** 一轮成功后，单个参与者再次零超时等待
- **THEN** 返回 -1，不复用上一轮的唤醒。
