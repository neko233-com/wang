## ADDED Requirements

### Requirement: R10-json-write — 根句柄与快照写入
正式 json 值 MUST 在赋值和函数参数传递时共享可替换的根，包括 null、数字及字符串。Json.Set 的空路径替换根；其它路径沿用读取分词规则，不匹配的中间节点按所需类型替换，为数组扩展补 null。Json.Get 取出的子树独立；Set、Put、Push 先对输入树取快照再写入，即使源和目标为同一句柄也不得产生环。方法和同名自由函数行为一致。Json.Order 不使用本路径模型。

#### Scenario: 重建根和别名
- **WHEN** 把 null 赋给别名，经函数写入 items[2].id，再通过别名将空路径改成数字
- **THEN** 双方先看到带两个空位的数组，随后都看到数字，早先读出的子树保持不变。

#### Scenario: 写入自身
- **WHEN** 把数组作为元素追加给自己，或用 Put 和 Set 写入同一对象
- **THEN** 写入前的有限快照可正常序列化，不保留指向父容器的可变引用。

#### Scenario: 写入扩容保护
- **WHEN** 一次 Set 的有效路径超过 128 段或新增数组槽位合计超过 1048576 个（含补位）
- **THEN** 写入前分别报告 json set path too deep 或 json set array growth limit exceeded，不部分改变原值。
