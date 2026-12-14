# Wang 语言阶段 4dadb29 的本机稳定证据

2026-12-14，NEKO233，精确提交 `4dadb2997645395e8381481ab9fb2a0d6e51725e`。

- Windows x64 MSVC：VM 串行、并行和 Cranelift 各 56,307 条相同身份，4 条 VM 预期跳过，原生 0 失败、0 不支持。51,968 条 conformance 的四种模式均通过，且核对了 10,000 帧回放。自链接、显式 hosted、最多八次顺序等待、C 跨进程记录和真实 .NET DLL 热更通过。其中三个分别阻塞的等待位置令独立 PE 线程数为 4、3、2，不据此推断 hosted 池占用。
- Kiri Linux x86_64 musl：同一 SHA 的静态 CLI 与静态 Cranelift hello 实际运行。锁定依赖下载后断开外部网络；Rust、格式、VM 串并行和原生全过，匹配 56,309 条，2 条 VM 预期跳过，原生 0 失败、0 不支持。
- 正常快进并重读远端 main，未打 tag 或发布。这不是 macOS、移动端、BlackEngine 或后续提交的证据。
