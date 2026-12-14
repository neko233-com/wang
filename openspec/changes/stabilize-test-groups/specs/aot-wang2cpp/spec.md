## ADDED Requirements

### Requirement: Windows-cpp-paths — MSVC 产物路径
编译器 MUST 将 -o 中的正斜杠转为 Windows 路径分隔符，再启动批处理。不得破坏 UNC 或把扩展路径前缀传给工具链。

#### Scenario: 相对输出目录
- **WHEN** 在 Windows 执行 build-cpp examples/hello.wang -o build/app
- **THEN** 生成 build/app/hello.exe，不把 build 作为命令解析。
