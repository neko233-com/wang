## ADDED Requirements

### Requirement: B9-posix-file — hosted 文件字节
Linux hosted native MUST 区分 UTF-8 文本读取与二进制读取，二进制不经过 C 串长度计算。纯内存字节操作不得要求文件入口。

#### Scenario: 非文本字节
- **WHEN** 写入含 NUL 和非法 UTF-8 的缓冲区后按缓冲区读回
- **THEN** 长度和每个字节均保持不变。
