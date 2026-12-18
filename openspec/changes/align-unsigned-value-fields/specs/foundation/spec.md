## MODIFIED Requirements

### Requirement: R1 类型身份与存储
编译器 MUST 按类型类别、模块限定声明和递归类型参数识别当前编译单元内类型；人类可读短名不得作为身份。struct MUST 是值，不得回退到 class。值结构为非空的 int32/uint32/float32 字段、上述类型的定长数组字段、uint64 标量及内嵌值结构的组合，嵌套最多十六层。按声明顺序内联，32 位标量和数组对齐 4 字节，uint64 对齐 8 字节。子结构保留自身大小与对齐。每个字段向上对齐，整体按最大字段对齐补齐，含填充最多 16 字节。循环嵌套或含引用字段必须拒绝。class 对象布局不公开。

#### Scenario: 同名与不同布局
- **WHEN** 两个模块各声明 Point
- **THEN** 两个类型键不同；短名查询报告歧义，限定名查询只命中一个。布局哈希包含字段名、标量类型或子布局指纹及偏移，不当作类型或存档 ID。

#### Scenario: 定长元素按完整大小排列

- **WHEN** 字段由两个 uint64 或两个仅含两个 32 位字段的 POD 结构组成
- **THEN** 两种数组大小均为 16，第二个元素均从偏移 8 开始；前者对齐为 8，后者为 4。数组的子结构指纹参与外层指纹，但不能代替元素的名义类型。


#### Scenario: 局部强成员不是裸数据

- **WHEN** 局部值结构符合上述私有声明且已证明每个成员的来源与使用方式
- **THEN** 大小为 16、对齐为 8，字段偏移为 0 和 8。每份活副本对每个强成员各持有一个强引用；先完整取得再替换，退出时按声明逆序释放当前强成员。


#### Scenario: 等宽不授权复制所有权

- **WHEN** 将含引用成员的值结构导出、内嵌、放进紧密行或跨函数边界传值
- **THEN** 即使大小和对齐与某个 POD 布局完全相同，检查仍在执行前拒绝。


### Requirement: R2 共享布局
检查器、VM、Cranelift 和布局查询 MUST 使用同一布局规则。向量 16 字节对齐。内部寄存器载体的对齐空隙、尾部填充及未使用槽位 MUST 清零，不能据此改变外部数据布局。

#### Scenario: 混合宽度与内嵌对齐
- **WHEN** 一个 uint32 字段后跟只含一个 uint64 的值结构，或一个 uint64 后跟一个 uint32
- **THEN** 两者大小均为 16、对齐为 8、偏移为 0 和 8。前者字节 4–7 为零，后者字节 12–15 为零。嵌套构造、整值复制和同步调用返回保留全部无符号位。

#### Scenario: 含填充的容量
- **WHEN** 声明顺序为 uint32、uint64、uint32
- **THEN** 因对齐空隙使第三个字段越过 16 字节，拒绝声明；不得重排以塞入寄存器。

#### Scenario: 三个坐标
- **WHEN** 查询三个 float32 的 Vector3
- **THEN** size=12，align=4，字段偏移依次为 0、4、8；不能自动导出为 C ABI。

#### Scenario: 内联的坐标对
- **WHEN** 值结构包含两个 float32 的坐标对及一个 float32 高度
- **THEN** size=12，align=4，字段偏移为 0、8；坐标对子布局改变时，外层布局哈希也改变。

#### Scenario: 单精度表达式
- **WHEN** 把整数字面量传入 float32 参数并计算 (16777216 + 1) - 16777216，所有操作数都已解析为 float32
- **THEN** 按数值转换而非位解释，逐表达式及复合赋值舍入，VM 与原生结果均为 0。

#### Scenario: 内联的定长数组
- **WHEN** 值结构声明 xy: [float32; 2]，后跟 z: float32
- **THEN** xy 内联占 8 字节，z 偏移 8，类型总大小 12、对齐 4；布局类型 ID 保留元素类型与长度，不当作动态数组。

### Requirement: Immutable packed local POD record arrays

One explicit immutable outer-local array of a supported four-byte-aligned value record and a count from one through eight SHALL occupy exact contiguous checked row payload, not a generic array of boxed values. Every initializer SHALL produce the same nominal checked record and evaluate in source order. Direct signed reads SHALL check bounds before addressing and return a value copy.

#### Scenario: Alignment is a storage obligation
- **WHEN** a packed local row requires eight-byte alignment directly or through its child
- **THEN** the checker refuses the declaration before VM or native storage selection. A multiple-of-eight stride does not establish base alignment.

#### Scenario: Nested record stride and measured storage
- **WHEN** source, a checked archive and the default Windows native executable construct and index local arrays of two and eight nested 12-byte Point records
- **THEN** the shared plan reports row stride 12, alignment 4 and payloads 24 and 96, with the same element results and evaluation order and no per-element allocation.

#### Scenario: Out of bounds and rejected operations
- **WHEN** a signed index is below zero or not below the fixed extent
- **THEN** the operation fails before a read, with no subsequent effect.
- **AND WHEN** code attempts a whole-array use, escape, write, unsupported element or unsupported binding context
- **THEN** the checker rejects it rather than choosing general array storage.
