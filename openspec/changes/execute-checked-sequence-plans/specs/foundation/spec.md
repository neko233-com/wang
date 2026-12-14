## ADDED Requirements

### Requirement: F1 共用序列构造与索引读取
VM 与 Cranelift MUST 使用检查后的序列元素类型和索引存储类别。列表和数组初始化从左到右各一次。读取索引必须先求值接收者，再求值索引，各一次。字节和视图使用各自有效窗口。具体 List 的可观察类型为 `list`，具体数组为 `array`；不能仅因构造使用同样的括号或底层槽位而混淆。只读或擦除值的原生动态类型查询不在此保证范围。

#### Scenario: 字面量构造与动态类型恢复
- **WHEN** 一个具体 List 从字面量或既有合法别名取得
- **THEN** 类型查询为 `list`；已有可见的共享存储不被复制。数组类型查询为 `array`。

#### Scenario: 索引顺序
- **WHEN** 读取索引的 receiver 与 index 都有副作用，或只覆盖一个字节窗口
- **THEN** receiver 先计算，index 后计算，二者各一次，窗口外访问拒绝。
