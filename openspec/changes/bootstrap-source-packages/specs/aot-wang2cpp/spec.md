## ADDED Requirements

### Requirement: R-bootstrap-parity — 缓冲消费者的 AOT 一致性
宿主 Cranelift 与 wang2cpp MUST 与 VM 一致：普通字段及下标赋值先求右侧值，再按顺序求接收者和下标；方法调用先求接收者再求实参。wang2cpp 的字符串 Len、Substr、IndexOf 与空分隔符 Split 按 Unicode 标量而非 UTF-8 字节处理。

#### Scenario: 有副作用的下标和多字节文本
- **WHEN** 以记录调用次序的方法作为缓冲区、下标、右侧值，并在汉字、补充平面字符之后取子串和索引
- **THEN** 普通赋值记录 312，显式 Set 记录 123，第三个字符的索引为 2，所有后端结果一致。

#### Scenario: 子串参数无效
- **WHEN** 宿主执行 Substr 且起点或长度为负数，或起点大于字符总数
- **THEN** VM、Cranelift、wang2cpp MUST 报相同原因并以非零码退出，不得返回自动纠正的子串；起点等于字符总数合法，超长截到末尾。
