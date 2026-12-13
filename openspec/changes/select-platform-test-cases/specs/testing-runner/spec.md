## ADDED Requirements

### Requirement: R11-platform — 平台限定测试
测试器 MUST 解析 @test 上唯一的 @platform("windows")、@platform("linux") 或 @platform("macos")，根据测试进程的宿主系统选择用例。无效参数和重复注解必须报错，不能静默跳过。

#### Scenario: Windows 专用系统调用
- **WHEN** 在 Linux 运行同时包含 Windows 限定和通用测试的文件
- **THEN** VM 将受限用例列为 skipped，native 不生成其测试入口，其他用例照常执行；严格模式仍拒绝零执行。
