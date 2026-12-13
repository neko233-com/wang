## ADDED Requirements

### Requirement: S9-loopback — 可靠 RPC 回环
解释器和 Windows x64 native SHALL 支持完整帧读写、echo 和二进制 add，按补码回绕求和；单帧上限 16 MiB。停止服务 MUST 退出 accept 循环并在排空期限后断开未完成连接。

#### Scenario: 分段和重用
- **WHEN** 复用连接发送多条请求，或客户端在关闭时保持空闲
- **THEN** 帧之间不串包，关闭后不再保留监听器和活动连接。
