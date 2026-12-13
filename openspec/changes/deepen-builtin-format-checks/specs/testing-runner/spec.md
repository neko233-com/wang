## ADDED Requirements

### Requirement: R10-builtin-vectors — 内置包回归
内置包门禁 MUST 在九个导入入口上覆盖正常使用与边界条件。生成的测试必须有独立预期值，按包名归组，可复现且不能把同一测试的重复运行累加。

#### Scenario: 内置包检查
- **WHEN** 检查生成的包级向量时
- **THEN** 内容漂移或重复的测试体报错，运行时无需生成器。
