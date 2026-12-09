# gc-free-mode — 引擎热路径的无 GC 内存模式

> 范围：`--gc=off` / `#nogc` 模块开关、arena 分配、零隐式分配检查、与托管模式的边界与同语义保证。
> 不含：托管模式的引用计数与循环回收（见 [`../gc-memory/spec.md`](../gc-memory/spec.md)）、所有权/借用长期模型（见 [`../ownership-memory/spec.md`](../ownership-memory/spec.md)）。
> 实现：规划层。当前仅托管模式（Rc + trial-deletion），无 arena。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| N1-mode-switch | `--gc=off` 与模块级 `#nogc` | [planned] |
| N2-arena | `arena { }` 作用域与 `arena.alloc` | [planned] |
| N3-no-implicit-alloc | 隐式堆分配编译期拒绝 | [planned] |
| N4-value-types | `struct` 值语义与切片视图零拷贝 | [planned] |
| N5-boundary | `@gc` 逃逸与 arena→GC 深拷贝 | [planned] |
| N6-determinism | 每帧分配量可测、帧时间可预测 | [planned] |
| N7-parity | 同源码在两种模式下行为一致（除分配策略） | [planned] |

## 约束

- **N1** MUST 是编译期开关；同一二进制内混用只允许通过 `@gc` 标注的边界函数。
- **N3** 字符串拼接、容器扩容、闭包捕获在 `--gc=off` 下无法证明走 arena 时必须报 `E_ALLOC_IN_NOGC`（带 span），禁止运行期退化到堆分配。
- **N2** arena 释放 MUST 为 O(1) 指针回退；禁止逐对象析构（析构钩子只在 `@manual` 下显式调用）。
- **N7** 同一 `.wang` 的 stdout MUST 在两种模式下逐字节一致；差异只允许出现在分配统计接口。
- **N6** `wang bench --alloc` MUST 输出每帧 alloc/free 字节数与峰值；确定性回归超过 5% 视为失败。
- **逃生舱**：`@gc` 函数回托管模式，跨边界值 MUST 深拷贝，禁止 arena 指针逃逸到 GC 堆。
