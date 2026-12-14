## ADDED Requirements

### Requirement: S11-hosted — Linux musl 原生 RPC
Linux hosted native MUST 使用独立接收线程及每连接工作线程，支持跨读分片的帧、多帧复用、echo、补码回绕 add、并发连接与单调时钟限时排空。空请求、超限和截断必须关闭对应连接，不能终止服务进程。

#### Scenario: 存在半帧连接时关闭
- **WHEN** 一条连接只发送部分帧头，另一连接完成请求，随后以有界预算关闭服务
- **THEN** 完整请求先得到正确响应，超时后半帧连接被释放，活动数归零，监听端口可重新绑定。

### Requirement: S12-interruption — 关闭不依赖对端继续发送
Windows 和 Linux 解释器及原生服务 MUST 在排空期限届满时打断阻塞的工作线程，完成注销后才返回；不能要求客户端先关闭。等待请求分片期间不得因内部轮询超时而截断有效帧。

#### Scenario: Windows 半帧断开
- **WHEN** 保持两个连接，一个只发出下一帧的单字节头，服务端发起限时关闭
- **THEN** 无需客户端进一步写入或关闭即返回，活动连接数为零。
