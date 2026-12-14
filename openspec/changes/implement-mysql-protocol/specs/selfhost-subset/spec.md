## ADDED Requirements

### Requirement: S12-byte-name — 自举缓冲类型名
子集编译器 MUST 将 `bytes` 和 `byte[]` 解析为同一字节缓冲类型，包括集合元素位置，不据此声称可编译完整 binary 包。

#### Scenario: 嵌套类型
- **WHEN** 对同一源文件解析 `List<bytes>` 和 `List<byte[]>`
- **THEN** 两者的内部类型标识均为 `L:byte[]`。
