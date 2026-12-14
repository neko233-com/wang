## ADDED Requirements

### Requirement: Native process argument envelope
Cranelift 原生程序的 `Sys.OsArgs()` 成功信封 MUST 返回与 `Os.Args()` 相同的真实实参数组，不含可执行文件名，不将空参删除或把含空格的参数拆分。

#### Scenario: 从命令行传入测试端口
- **WHEN** 使用 `os.args()` 读取调用者传入的端口、带空格文本和空字符串
- **THEN** 依次取得三个原始参数，不能以固定空数组代替。
