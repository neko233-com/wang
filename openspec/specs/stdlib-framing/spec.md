# stdlib-framing — 二进制长度前缀与分块读取

## Purpose

定义独立于文件和套接字的 Wang 帧编解码器。已写待验。

## Requirements

### Requirement: F1-prefix — 独立长度前缀

framing MUST 是仅依赖 binary 和内存原语的 Wang 包。四字节小端、四字节大端、规范无符号变长三种格式的头部只计算 payload 字节数，不含前缀。编码结果独立于输入，不依赖文件、文本转换或网络。

#### Scenario: 含零的非文本负载
- **WHEN** 对 00 FF 使用三种前缀
- **THEN** 结果依次为 0200000000ff、0000000200ff、0200ff。

### Requirement: F2-decoder — 每步一帧与限额

解码器 MUST 跨块接收头和载荷，返回块内下一未读字节位置，每步最多交付一帧且不保留输入引用。空帧和等待更多数据必须可区分。必须在按长度分配或缩窄整数前检查用户限额，包括 uint64 最高位为 1 的情况。非法头或超限立即终止；结束时区分不完整头和载荷，失败后不再交付结果。空闲结束幂等。

#### Scenario: 粘包与分片同时存在
- **WHEN** 一块含上一帧最后一个字节和一个完整空帧
- **THEN** 第一次只返回上一帧且 next 为 1，第二次从 next 继续交付空帧，后续 finish 成功。

#### Scenario: 过大长度与截断
- **WHEN** 头声明的长度超过上限或流在有效载荷中间结束
- **THEN** 分别报告 too_large 或 truncated_payload，不交付残片。
