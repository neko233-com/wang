## ADDED Requirements

### Requirement: T10-hosted-runtime — 日志、所有权与地址按需链接
Linux 静态产物 MUST 只在需要时保留日志、所有权、指针分配与外部函数解析入口。不得因一个整数控制块链接网络、文件或日志分派。

#### Scenario: 静态入口检查
- **WHEN** 分别构建 hello、纯整数所有权、仅分配指针和只写日志的程序
- **THEN** nm 中 hello 不带这些入口，其余程序仅保留对应能力。
