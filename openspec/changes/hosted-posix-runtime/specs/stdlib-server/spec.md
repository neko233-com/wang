## ADDED Requirements

### Requirement: S10-codec — 帧编码独立于传输
Windows 与 Linux native MUST 在不需要 RPC 服务端或套接字的情况下实现相同的小端帧编码、长度读取、int64 对打包和首整数读取。Linux hosted 链接仅调用编解码的程序时不得引入监听或连接依赖。

#### Scenario: 字节往返
- **WHEN** 打包负数、空帧、含零字节的负载并读取短帧
- **THEN** 字节与解释器一致，短帧长度为 -1，短整数读取为 0。
