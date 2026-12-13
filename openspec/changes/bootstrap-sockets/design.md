# Design
## Context
原生后端按专用 ABI 调用平台代码，自举产物仅有 Str、Buf、arena。
## Goals / Non-Goals
直连系统套接字，真实并发服务；不实现 TLS、协程调度、数据库服务端。
## Decisions
按可达 IR 发射 C11 片段。Winsock/POSIX 共享帧逻辑，收发直接访问缓冲。主线程拥有句柄表，工作线程不调用 Wang 分配器。服务端锁保护活动列表，超时用 shutdown 唤醒。
## Risks / Trade-offs
线程随连接数增长；用半帧、断流和复用测试资源释放。错误沿用自举进程诊断而非解释器错误信封。
