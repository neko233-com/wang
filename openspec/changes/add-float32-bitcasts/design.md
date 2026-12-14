## Context

float32 的内部调用载体是 f64，uint32 用 i64 槽承载；不能把两个载体直接互换。原始列已保证精确读取四字节位型，数值转换应该遵循相同 binary32 表示而非复制另一份存储模型。

## Decisions

类型检查通过已知 Math 内建签名检查参数和宽度。VM 用 Rust f32 的 to_bits/from_bits；Cranelift 在 f64 载体和 f32 标量之间收窄/拓宽，并对 f32/I32 位解释，返回经零扩展的 uint32。转换仅求值一次参数，不调用 C runtime。NaN 表示在数值边界统一成 0x7fc00000，原始列的读写不规范化任何位。Math 权限沿用普通内建分派；用户在确实需要数值转换时显式使用 Math，库 SoA 单独不需要该权限。

## Trade-offs

不保证在普通数值变量中保留 NaN 的原始符号、信号位或负载；这由整数原始位型 API 保留。没有新增通用 bitcast 语法、float64 位转换或任意指针操作。
