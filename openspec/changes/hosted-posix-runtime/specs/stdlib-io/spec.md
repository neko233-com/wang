## ADDED Requirements

### Requirement: R7-posix — hosted 流
Linux hosted native MUST 核对读写句柄类型，拒绝已关闭句柄，读取上限为 1 至 1048576 字节，定位使用 start/current/end 三种来源。

#### Scenario: 重定位
- **WHEN** 在同一文件写入分块内容，定位后分段读取
- **THEN** 返回字节数及数据与 VM 一致，结束位置读取返回空串。
