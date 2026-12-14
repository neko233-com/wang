## Why
Kiri Linux x86_64 严格原生套件中网络、服务端和综合示例三个文件仍拒绝编译，帧编解码可用但没有真实传输。

## What Changes
按操作域提供 POSIX 套接字、直接字节窗口及有界排空的 TCP 服务端，不把网络依赖带入只做内存、帧处理或文件操作的程序。补齐错误诊断与回环回归。

## Capabilities
### Modified Capabilities
- stdlib-network: Linux musl 原生 TCP/UDP、读超时和地址。
- stdlib-server: Linux 原生多连接、流式 RPC 与关闭。
- stdlib-bytes: 原生字节窗口不经文本转换。
- module-trimming: 网络与纯计算独立裁剪。

## Impact
Cranelift、内嵌 C 运行时、Windows 导入表、解释器套接字与服务关闭、测试和文档；不修改第三方库和语言语法。
