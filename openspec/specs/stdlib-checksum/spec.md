# stdlib-checksum — 增量校验与分块合并

## Purpose

定义二进制传输和文件分块的独立可选校验包。仅用于差错检测。已写待验。

## Requirements

### Requirement: C1-values — 可增量 32 位校验

checksum MUST 用 Wang 实现 CRC-32/IEEE、CRC-32C/Castagnoli 与 Adler-32。输入为原始字节，结果为非负 int64。整段、连续多块与有效子窗口的结果必须一致。读出结果不终止状态，reset 恢复对应初始值；非法窗口返回 false 且不改变状态。

#### Scenario: 独立校验向量
- **WHEN** 依次写入 ASCII 1234 和 56789
- **THEN** 结果按十六进制分别为 CBF43926、E3069283、091E01DE。

### Requirement: C2-combine — 按顺序合并独立分块

对前缀状态调用 combine 时 MUST 使用后缀校验值及后缀字节长度计算拼接结果，不重读或分配等长原文，不改变前缀。长度为非负 int64，超范围校验值、无效空后缀或负长度返回 -1。CRC 只在显式选择时构造多项式表。调用方负责使用相同算法和正确顺序。

#### Scenario: 合并与继续写入
- **WHEN** 计算前缀与后缀的独立校验值，合并后再将原始后缀追加到前缀状态
- **THEN** 合并值和追加后校验值一致，分块方式不影响结果。
