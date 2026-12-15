# 局部紧密列表：PackedList<float32>

需要可增长、连续存储的二进制 32 位浮点序列时，在普通同步函数中显式选择 `PackedList<float32>`。普通 `List<float32>` 与 `[float32]` 的布局、赋值和 API 均不改变。

```wang
fn main() {
    let samples: PackedList<float32> = List.NewPackedFloat32(1);
    let other = samples;
    Assert(samples.TryPush(1.5));
    let saved = samples.Get(0);
    Assert(other.TryPush(2.0));
    other.Set(0, -3.5);
    Io.Println(saved);
    Io.Println(samples.Len());
}
```

这里 `saved` 始终是 1.5，`samples.Get(0)` 变成 -3.5，两种名字可见的长度和容量都变成 2。绑定不可改，内容可改。只有一个所有者，别名不复制元素或保存数据地址。

## 边界

- 首版每个无注解、非泛型、非外部、同步自由函数只在最外层允许一次创建，须显式写出类型，用 `let` 绑定。该层的直接 `let alias = samples;` 或同类型标注可继续引入别名。调用另一个函数时，它拥有独立的局部存储。
- 构造需要内建 `List` 和 `Bytes` 均获准。底层存储不是 Wang 变量，不可拿到原始字节或视图。不可把列表本身当作参数、返回值、字段、容器成员、`any`、`List<T>`、可重绑变量、借用或异步状态。没有 `[]`；下标操作必须通过方法。VM 与 Windows x64 MSVC 目标原生生成支持这一层；不是可导出的 ABI。
- `List.NewPackedFloat32(capacity: int32)` 以长度零创建。容量范围 0 到 536870910；非法容量或初始分配失败走错误路径，不返回可继续使用的空壳。正常离开函数时释放本次调用的唯一所有者。
- `Len()` 和 `Capacity()` 返回以元素为单位的 `int32`。 `Get(index: int32)` 读出 `float32` 值副本，`Set(index: int32, value: float32)` 替换一项，不改变长度。范围为 `0 <= index < Len()`；越界报错，不以零代替。按源顺序将每个实参求值一次，随后才检查范围。
- `TryPush(value: float32)` 成功时追加并返回 `true`。空间用完时从 0 增到 1，此后翻倍，最后一次截到上限。达到上限或无法预留新缓冲时返回 `false`；追加本身不改原内容、长度、容量和别名关系。参数表达式已发生的效果不会回滚。
- 元素按 `Math.Float32ToBits` / `Math.Float32FromBits` 的数字语义存取，包括有符号零、无穷和规范化的 NaN（0x7fc00000）。要保留任意 NaN 位型请显式使用字节 API。

## 容量与费用

连续区域为 4 字节小端长度，后接容量个 4 字节小端槽。有效载荷是 `4 * Len()`，不是整个分配。首部、未使用的容量、运行时描述、终止字节和分配器开销另计。扩容保留原内容，在更新数据前可能同时占用新旧两块空间；确认成功后更新新槽，最后发布长度。VM 堆记录与 Win64 运行时分配器不同，不据此承诺通用零分配、操作系统立即回收或无内存峰值。

见[正常用例](../tests/fixtures/packed-float32-list.wang)和[有限验证方案](../openspec/changes/add-checked-packed-float32-list/validation.md)。

## 作用域内按区间读取

已有局部列表时，可在嵌套块中创建一个不复制元素的 `PackedRead<float32>`：

```wang
{
    let rows: PackedRead<float32> = samples.ReadSpan(1, 2);
    Io.Println(rows.Get(0));
}
```

`start` 和 `count` 是两个 `int32` 元素数，不是字节。按从左到右各求值一次；求完后须同时满足 `0 <= start <= samples.Len()` 和 `0 <= count <= samples.Len() - start`。可在末尾申请零长度；读取只通过相对下标 `Get`，合法范围为 `0 <= index < rows.Len()`。Get 返回普通浮点值，不返回引用。

同一所有者一次只允许一个活跃只读区间；块内通过原名或任一列表别名调用 `Set` 或 `TryPush` 都被拒绝，即使不需要扩容。离开块（含 `break`、`continue` 和返回）后才可改动该列表；没有可保留到后续扩容的指针。这不是可传递值，不能作为参数、返回、装箱、另起任务或转换为 bytes/memview，也不能给区间本身起别名。普通独立函数创建自己的列表不受调用者区间影响。当前只支持这一种不可写的局部区间，不表示通用借用或跨平台验收。

见[正常样本](../tests/fixtures/packed-float32-read-span.wang)及[验证方案](../openspec/changes/add-checked-packed-read-spans/validation.md)。
