## ADDED Requirements

### Requirement: F1 共用文本插值与缓冲区显示
VM 与 Cranelift MUST 按源码顺序各执行一次插值操作数。bytes 与 memview 转文本时必须用当前有效窗口的逐字节小写十六进制快照，不能显示句柄或要求字节为合法 UTF-8。bytes 形如 `b"00ff"`，memview 形如 `memview(2) b"00ff"`；该规约适用于 ToString、插值及直接打印。

#### Scenario: 非文本字节与窗口别名
- **WHEN** 视图覆盖包含 0x00 或 0xff 的字节，且底层缓冲随后改变
- **THEN** 两端都展示视图的相同长度和字节；旧文本不随缓冲改变，新文本反映新的快照，而不是地址。
