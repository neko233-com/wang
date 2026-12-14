## ADDED Requirements

### Requirement: F1 原生文本需有已检查表示
Cranelift 的 ToString MUST 按检查类型使用与插值相同的文本渲染。已支持的数组和列表按元素输出。对尚无原生文本表示的类型 MUST 在构建时明确拒绝，不得把底层句柄解释为整数、不产生 VM 回退。VM 的现有显示范围不变。

#### Scenario: 列表与类对象
- **WHEN** 分别请求整数列表及类对象的 ToString
- **THEN** 两端格式化列表元素；对尚无原生表示的类对象，VM 保持已有显示，Cranelift 明确构建失败，不以地址代替内容。
