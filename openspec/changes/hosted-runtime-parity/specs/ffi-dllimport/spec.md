## ADDED Requirements

### Requirement: Hosted native 指针与 ABI
64 位 Linux hosted Cranelift MUST 支持零初始化分配、按地址偏移的整数与浮点读写、指针槽、独立 UTF-8 C 字符串和释放，空地址、在已知缓冲内起始的越界访问与重复释放必须明确失败。标量调用使用目标约定，不得把 Windows API 当作 POSIX 接口；缺库或符号不得静默返回零。

#### Scenario: 独立缓冲
- **WHEN** 指针存入对象或列表、按宽度读写，或构造临时表达式的 C 字符串
- **THEN** 字节精确，字符串结尾为零，对非分配基址的释放显式报错。
