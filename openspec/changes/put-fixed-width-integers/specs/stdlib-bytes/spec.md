## ADDED Requirements

### Requirement: B15-put-integer — 可恢复定宽整数写入

binary MUST 以 Wang 实现 `put_int_le`、`put_int_be`、`put_uint_le`、`put_uint_be`。起始位置为零基字节偏移，字段宽度 1 至 8 字节。成功写入指定字节序的精确值并返回宽度，其他字节不变；有符号按二补码，无符号八字节支持 uint64 全域。宽度或偏移非法、目标越界、数值超限一律返回 0，不写任何字节，不触发 Panic。原 write 接口的错误行为不变。

#### Scenario: 三字节有符号与全宽无符号
- **WHEN** 在非零偏移以三字节小端写入 -257，或以八字节大端写入 uint64 最大值
- **THEN** 分别得到 FF FE FF、八个 FF，返回 3 和 8，窗口外哨兵字节原样保留

#### Scenario: 先确认范围再写
- **WHEN** 写入七字节字段的值为 uint64 最大值，或仅剩两字节却要求写入三字节，或偏移为 int32 最大值
- **THEN** 均返回 0，目标缓冲每个字节保持不变
