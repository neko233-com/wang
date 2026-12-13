## ADDED Requirements

### Requirement: B8-hosted-buffer — Linux 纯内存缓冲区
Linux hosted native 的纯内存字节操作 MUST 不拉入 Windows 文件系统分派。尚未移植的文件读缓冲入口必须显式拒绝。

#### Scenario: 只使用缓冲区与视图
- **WHEN** 对缓冲区做切片、共享视图和索引写入，不调用文件系统
- **THEN** Linux musl 产物可以链接，执行结果与解释器一致。
