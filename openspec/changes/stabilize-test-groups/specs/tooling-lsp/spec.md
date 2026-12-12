## ADDED Requirements

### Requirement: R7-format-walk — 目录边界
格式化目录 MUST 不跟随内部链接、重解析点或生成的临时目录；仓库有意非法的语法夹具按显式排除清单处理。

#### Scenario: 目录链接形成环
- **WHEN** 目录含返回上级的符号链接
- **THEN** 不进入链接，普通文件恰好检查一次；显式传入非法文件仍报错。
