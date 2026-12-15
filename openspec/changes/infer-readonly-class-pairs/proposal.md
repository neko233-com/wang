## Why

只读的键值对需要两个独立的类型。现有推断只给第一个字段分配槽 0，两个字段在构造时直接报 `E_GENERIC_CLASS_DECL`；简单地让两个字段共享槽又会抹去键和值的区别。

## What Changes

- 支持每个参数恰好对应一个只读字段的一至两个类型参数类，按名推断，按声明顺序求值，按限定声明和参数元组缓存。
- 允许每个字段独立提供直接 getter，在符号层拒绝交换类型参数，即使具体实参同型。
- 保留现有同步局部、标量类型、只读、动态边界和 64 个类实例上限。

## Capabilities

### Modified Capabilities

- `type-system-generics`: R8 只读泛型类构造推断与 getter。

## Impact

只改 `checker/generic_class.rs` 的模板证明和实例生成，复用 VM 和 Cranelift 的受检构造计划。不改语法、编辑器协议、归档和值布局 ABI、反射入口或异步上下文。
