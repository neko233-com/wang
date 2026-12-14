## ADDED Requirements

### Requirement: F3-source-windows — 从有效区写入完整帧

`put_frame_le_window`、`put_frame_be_window`、`put_frame_varint_window` MUST 仅编码源缓冲从 src_offset 开始的 count 字节，结果与 F1 对该片段独立编码相同。偏移和长度按 int32 字节计，必须先检查整个源区和目标空间。允许源目标重叠，结果等同于先快照源区；不得按载荷长度新建临时字节缓冲。成功返回含头字节数，范围外不变；无效源区、目标偏移或容量不足返回 0，目标完全不变。

#### Scenario: 帧头和载荷都与源区重叠

- **WHEN** 128 字节的原始数据位于输出缓冲的帧起点
- **THEN** 变长帧完整写入 130 字节，头为 80 01，后接原始的全部 128 字节。只有 129 字节可写时原数据与哨兵不变。

#### Scenario: 末尾空窗口

- **WHEN** 从等于源长度的偏移写入 0 字节
- **THEN** 仍输出空帧头；偏移再增加 1 或长度为负则拒绝。

### Requirement: F4-bounded-next — 只读取当前有效区

`Decoder.next_window(chunk, offset, count)` MUST 仅消费半开区间 [offset, offset + count)，与 F2 共享状态。Step.next 为原缓冲绝对字节下标。已失败或已结束优先。活动解码器收到负偏移、负长度或越界窗口 MUST 返回 invalid_window，next 为原 offset，不消费、不交付、不改变状态，允许修正重试。合法窗口内的非法头与超限仍为永久失败。原 next 的非法偏移仍为永久 invalid_offset。

#### Scenario: 固定容量与实际字节数不同

- **WHEN** 缓冲为 04 41 58 59 5A，本次只收到前两字节，格式为 varint
- **THEN** next_window 返回 ok、未 ready、next 为 2；收到另外三个有效载荷字节后才交付原始的 41 和新收到的三个字节。

#### Scenario: 分片拒绝后继续

- **WHEN** 已读到一部分头或载荷，下一窗口越界，随后重试一个合法窗口
- **THEN** 中途拒绝不影响已收数据，重试时按原位置继续。空窗口不推进；同一窗口内有多帧时只返回第一帧，继续点可直接用作下一个 offset。
