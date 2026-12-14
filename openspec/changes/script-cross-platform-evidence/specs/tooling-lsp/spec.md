## ADDED Requirements

### Requirement: R10-script-input — 管道全文
wang script --input SHALL 将 UTF-8 标准输入完整保留为隐式 string 参数 input，仅接受内联源码或文件，不可与 --each 或显式 main 并用。检查阶段不得读取数据。

#### Scenario: 可信脚本处理外部数据
- **WHEN** 使用 --input -e 并重定向含换行、引号的输入
- **THEN** input 保留原文而不是执行为源码，参数及模块策略不变。
