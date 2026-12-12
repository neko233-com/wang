## ADDED Requirements

### Requirement: R2-builtin-catalog — 核对内置包
官方包目录 MUST 与内置注册表、真实源码和测试文件一一对应，区分已运行和未支持的后端。

#### Scenario: 目录漂移
- **WHEN** 目录漏登一个内置包或测试路径无效
- **THEN** 回归检查失败并报告包名。
