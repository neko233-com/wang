## ADDED Requirements

### Requirement: R19-native-collections — 可变集合与快照
以解释器为基准，Cranelift MUST 为 Map、Set、Queue 实现 Clear，清空后可复用，别名看到同一状态。Map.Values 和 Set.Values 必须返回插入顺序的浅快照，后续容器增删不影响快照；只读视图可读取但不能写。Map.GetOr 在键缺失时返回传入的默认值，存在的零值不能误判成缺失。类型槽需保留浮点数和布尔值；环形队列跨尾部扩容不能丢失先入元素。

#### Scenario: 清空、只读访问及缺省
- **WHEN** 通过只读别名获取快照，原集合 Clear 后查询缺失键，再写入新元素
- **THEN** 快照仍保留旧元素，别名看到新集合，缺失键返回显式默认值。

#### Scenario: 队列跨界扩容
- **WHEN** 四个元素入队，移走两个，再加入超过原容量的元素
- **THEN** 出队顺序与入队顺序一致，Clear 后可正常再次入队。

### Requirement: R20-native-runtime-link — 运行时缺失诊断
Windows 自研链接器 MUST 在生成 EXE 之前拒绝未解析的内部 wang_ 符号，指出需重建的运行时资产。不得把它们错误导入 kernel32.dll。其他系统外部符号的分类不变。

#### Scenario: 使用旧的集合运行时
- **WHEN** 生成代码需要 wang_map_clear 而预编译运行时未定义它
- **THEN** 链接失败并提示更新资产，不能产生加载失败的可执行文件。
