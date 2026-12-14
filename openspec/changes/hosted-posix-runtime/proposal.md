## Why
Linux x86_64 已能运行纯计算测试，但共用系统分派的 15 个测试文件仍因 Win32 及未定义同步符号无法链接。平台支持不能依赖 VM 回退。

## What Changes
按操作域拆分 hosted 链路，提供 POSIX 同步、时钟、命令行、沙箱文件和流操作。保持 Windows freestanding 路径，真实运行 Linux 静态产物。

## Capabilities
### Modified Capabilities
- module-trimming: 系统依赖按域裁剪。
- stdlib-sync: 线程安全的同步等待与原子操作。
- stdlib-server: 将纯帧编解码与监听、连接解耦。
- stdlib-fs: 沙箱文件、环境和参数。
- stdlib-io: 流与定位。
- stdlib-bytes: 不经 UTF-8 转码的二进制文件。

## Impact
W2 Cranelift、解释器条件通知、原子数值信封和内置库测试，不改变主语言语法。macOS 需另行实测。
