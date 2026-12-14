## ADDED Requirements

### Requirement: B17-binary16 — 半精度数值字段

`binary_float` MUST 用 Wang 在调用方的 bytes 中读写两字节 IEEE 754 binary16 字段。偏移为零基 int32，允许非对齐，`_le` 小端，`_be` 大端。读取 `read_float16_le/be` 必须把非 NaN 值精确扩为 float32；写入 `write_float16_le/be` 和 `put_float16_le/be` 接收 float32，按最接近值、中点取偶舍入，保留有符号零、次正规值和无穷。绝对值达到 65520 的有限输入舍入为同号无穷。数值 NaN 统一为正静默 NaN，读出 float32 位型 7fc00000，写入 binary16 位型 7e00。原始 NaN 载荷仍由整数接口传递。

单字段操作 MUST 在修改前检查整个两字节窗口，不创建临时字节缓冲。成功写入只改窗口内字节，put 返回 2。负偏移或空间不足时读写入口沿用 `binary: invalid field`；put 返回 0，目标不变。既有 binary32/64 和整数接口不变。

#### Scenario: 非对齐小端、字节序交换和特殊位型

- **WHEN** 小端读取偏移 1 的 01 00、00 80、35 FD，再分别作为大端半精度写入
- **THEN** 读出值分别为 2⁻²⁴、负零、规范静默 NaN，写入 00 01、80 00、7E 00，字段外字节不变

#### Scenario: 进位与中点取偶

- **WHEN** 分别写入 1 + 2⁻¹¹、1 + 3×2⁻¹¹、−2⁻²⁵、最大次正规与最小正规之间的中点、65504 和 −65520
- **THEN** 大端位型依次为 3C00、3C02、8000、0400、7BFF、FC00

#### Scenario: 窗口不足后重试

- **WHEN** 在仅余一字节、负偏移或 int32 最大偏移执行 put，再以有效偏移重试
- **THEN** 前三次均返回 0 且缓冲未变，重试返回 2 且只写目标字段
