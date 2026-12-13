## ADDED Requirements

### Requirement: B13-varint — 全宽变长整数

binary MUST 用 Wang 编解码规范的无符号 64 位低组在前的七位变长整数，及先 ZigZag 再变长编码的有符号 int64。按偏移读取一个值，成功提供消耗字节数。截断、非最短编码、溢出、偏移非法时 MUST 返回明确错误，消耗为零，不把后续字段当成本字段。写入先确认整个窗口，容量不足或偏移非法返回零且不改缓冲。

#### Scenario: 有符号最小值
- **WHEN** 编解码 -9223372036854775808
- **THEN** 编码为九个 FF 后接 01，解码消耗十字节，恢复原数。

#### Scenario: 区分可重试和永久错误
- **WHEN** 输入为 80、80 00 或连续十个 80
- **THEN** 分别报告 truncated、non_canonical 和 overflow，只有第一种能靠追加字节补全。

### Requirement: B14-copy — 重叠窗口与完整位模式

binary MUST 在复制前检查两个 byte[] 窗口，重叠复制按原始源字节生效，非法窗口返回 false 且不改目标。显式全宽 uint64 定长入口按大小端传递全部 64 位，不改变原 int64 接口的越界约束。

#### Scenario: 向右覆盖
- **WHEN** 在 abcde 内把起始四字节复制到偏移 1
- **THEN** 得到 aabcd，不是 aaaaa。
