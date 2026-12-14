## ADDED Requirements

### Requirement: Hosted Linux 日志
Linux hosted native MUST 支持级别过滤、占位符、固定时钟、pattern 与 JSON、UTF-8 文件路径、按条数和字节轮换。过滤前求值但不过早格式化。记录写入与轮换须互斥，stdout 和 stderr 的原始字节必须与固定时钟下的解释器输出一致。

#### Scenario: 双流与滚动
- **WHEN** 使用固定时钟分别输出 INFO、WARN、ERROR 并让文件超出条数或字节限制
- **THEN** WARN 和 ERROR 只走标准错误流，其余可见级别走标准输出；滚动文件按日期编号，内容不拆行。
