## ADDED Requirements

### Requirement: T9-network — 套接字按需链接
Linux native MUST 将网络窗口、网络常规调用、服务端和纯字节操作分开链接。仅用帧或 byte[] 的程序不得保留网络收发或服务端入口。

#### Scenario: 按符号验证
- **WHEN** 分别对帧编码、字节、UDP 回环和 RPC 的静态 ELF 运行 nm
- **THEN** 前两者没有网络分派，UDP 无 RPC 服务入口，RPC 有真实收发和服务入口。
