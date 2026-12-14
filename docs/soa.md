# soa：按列保存 int32 数据

`import soa;` 无需外部依赖。表是共享的可变对象，向量是可复制的值。完整程序见 [粒子位置更新](../examples/soa.wang)。

```wang
import soa;

fn main() {
    let p = soa.int32_table(5, 2);
    p.store4(0, 0, Simd.Int32x4(1, 2, 3, 4));
    p.set(0, 4, 5);
    let x = p.load4(0, 0);
    p.store4(1, 0, Simd.Add(x, x));
    Io.Println(p.get(1, 3));
}
```

上例输出 8。两个字段按 `[x0 x1 x2 x3 x4][y0 y1 y2 y3 y4]` 存放，而不是交错排列。每个元素占 4 字节；小端连续，无填充。列首不保证 16 字节对齐，原生读写使用允许未对齐的 128 位访问。

- `soa.int32_table(rows, columns)`：非负行数、正列数；先检查乘法溢出，数据区不超过 2,147,483,647 字节。内存是否足够仍由宿主决定。只读字段 `rows`、`columns`、`data`；`data` 的内容可变。
- `get(column, row)` / `set(column, row, value)`：从 0 开始，字节偏移为 `4 * (column * rows + row)`。
- `load4(column, row)` / `store4(column, row, value)`：同列连续四行。整块必须在列内，不能借用下一列空间。余下 1–3 行用标量处理。加载后修改表不会改变先前的向量。
- 需要自定义字节布局时使用 [Simd.Load / Store](stdlib.md)，它们只检查字节范围，不理解列边界。向量逐通道运算回绕，不提供跨线程原子性。

当前仅覆盖 int32 列和 int32x4 值；不是通用值结构声明、自动向量化或外部 C ABI。未承诺特定 CPU 的加速倍数。
