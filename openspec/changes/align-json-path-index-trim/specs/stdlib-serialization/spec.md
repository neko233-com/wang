## ADDED Requirements

### Requirement: R16-json-bracket-trim — 普通 JSON 路径的括号下标

普通 JSON 的 `Get`、`Has`、`Set`、`Remove`（方法和自由函数）MUST 按 R4 使用相同的路径分词。只有方括号内的下标文本裁去两端 Unicode White_Space，再按现有无符号下标规则解析：允许一个 ASCII `+`、至少一位 ASCII 数字和前导零。不得裁剪裸段、普通对象键或数字中间的字符。R10 的路径深度、数组扩容预检和实际写入 MUST 使用同一组有效段。不改变无效下标片段的既有处理方式，也不改变 `Json.Put` 或 `Json.Order` 的字面键。

#### Scenario: 读取显式 null 和缺失元素

- **WHEN** `players` 为含两个元素的数组，第二个元素为 null，使用 U+3000 和 U+00A0 分别包围括号内的 `+01` 和 `2`
- **THEN** 两次读取都得到 null，但前者存在、后者不存在；去掉这两处空白后结果不变。

#### Scenario: 修改与删除命中同一位置

- **WHEN** 从已有数组按带空白的下标写入较远元素的字段，再删除前面的一个元素
- **THEN** 原数组不会误换成对象，空位补 null，删除后下标前移，写入前取出的快照不变。

#### Scenario: 下标不是整条路径的清理规则

- **WHEN** 字面对象键含首尾空白，或者括号中出现 U+FEFF、U+200B、NUL 或数字间的空白
- **THEN** 对象键按原文匹配；以上下标不能被裁成有效数字，仍按 R4 解析器的原有规则跳过该无效片段。

#### Scenario: 预检与写入按同一规则计数

- **WHEN** 可识别的带空白下标使路径达到 129 段，或在空数组中写入下标 1048576
- **THEN** 根据 R10 分别报 `json set path too deep`、`json set array growth limit exceeded`，不写入部分结果。
