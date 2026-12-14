## ADDED Requirements

### Requirement: T8-posix-dispatch — hosted 系统分派
非 Windows 的 hosted Cranelift 目标 MUST 按操作域引用同步、时钟和文件入口，不得因为一处计时或原子量调用就保留 Windows 文件和网络分派，也不得用返回成功的空桩。

#### Scenario: 独立二进制
- **WHEN** 在 Linux musl 上分别构建只用原子量、只用时钟和使用文件读写的无插件程序
- **THEN** 三个程序均能静态链接运行，前两个不保留文件分派函数。
