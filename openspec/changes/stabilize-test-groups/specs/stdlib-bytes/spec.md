## RENAMED Requirements

- FROM: "### Requirement: B7-aot — native AOT 边界 [planned]"
- TO: "### Requirement: B7-aot — native AOT 边界 [partial]"

## MODIFIED Requirements

### Requirement: B7-aot — native AOT 边界 [partial]

Windows x64 native SHALL 以独立可写字节存储实现字面量、分配、索引、切片、视图和二进制传输；不允许伪装为 hex 或损失 UTF-8 字节。未支持操作必须显式拒绝。

#### Scenario: 实现 native 字节通路后执行同一测试

- **WHEN** 运行字节与 TCP/UDP 回环套件
- **THEN** 切片独立、子视图写穿透、缓冲区窗口之外不变，结果与解释器一致。
