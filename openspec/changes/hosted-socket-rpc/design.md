## Context
现有两个网络读窗口共用 bytes 分派；在该分派中直接引用 socket 会污染纯内存程序。Windows 的 RPC 依赖 Win32 线程。

## Decisions
- 以独立函数接收原有整数操作号和槽，复用字节结构与帧编解码。类型化网络表不暴露 fd；锁外进行阻塞 I/O，副本持有 fd 生命周期。
- 服务端为独立监听器，使用 poll + 唤醒管道打断 accept，一个连接一个线程；处理分段、限制 16 MiB、处理短写和对端断开。停止时加入接收线程，按单调时钟排空，强关并等待 worker 注销。
- 实际 Kiri 静态产物同时检查符号、错误退出和回环。Darwin 仅交叉编译，Windows 仍走原 ABI。

## Risks
不能在持有注册表锁时进行 DNS、读写或 join。不得把内存缓冲区或帧编码验证推断成 WebSocket/TLS 已可用。

Windows 的旧固定数组把槽索引当作句柄编号。改为受 SRW 锁保护的类型化登记表，单调编号。复用已有 Winsock 与 freestanding 分配器，保留调用 ABI。

实测 Windows 仅 shutdown 并不能唤醒已进入阻塞 recv 的线程。Windows worker 通过非阻塞套接字与有界 WSAPoll 检查强制退出标志，排空期间仍正常读写；Unix 保持阻塞 I/O。服务对外仍为线程模型。
