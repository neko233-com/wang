## ADDED Requirements

### Requirement: B10-hosted-net — Linux 字节流
Linux hosted native MUST 在调用方给定的 byte[] 或 memview 窗口内直接收发，先检查偏移与长度，不触及窗口以外的内存。

#### Scenario: 子视图 UDP 截断
- **WHEN** 含零和高位字节的数据报比视图窗口更长
- **THEN** 返回实际写入长度，窗口之外不变，数据报其余部分不作为下一次的输入。
