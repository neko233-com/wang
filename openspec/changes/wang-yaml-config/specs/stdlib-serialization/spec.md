## ADDED Requirements

### Requirement: R8-yamlconfig — Wang 单文档配置解析
内置包 `yamlconfig` MUST 由 Wang 实现。parse(text: string) 返回 json，支持按空格缩进的映射与序列、序列内紧凑映射、单引号及 JSON 双引号字符串、注释、空值、布尔和十进制数。映射按字面键拒绝重复；非法缩进、多文档、标签、锚点、别名、块标量和不支持的集合语法必须失败，不得降为普通字符串。原正式 Yaml 命名空间不缩减。

#### Scenario: 配置结构和保序
- **WHEN** 配置含多条服务器记录、引号内的井号、未加引号的布尔值和引号内的数字
- **THEN** Json 路径按原序读出记录，字符串不被注释截断或转换为数字，缩进错误和重复键被拒绝。
