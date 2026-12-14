## 1. 契约及实现

- [x] 1.1 明确 stdlib-bytes 数值、字节、成本及无部分写入契约。
- [x] 1.2 在 crates/wang-core/stdlib/binary_float.wang 实现并复用 binary 的窗口检查。
- [x] 1.3 更新 docs/binary-float.md、docs/stdlib.md；添加同名测试、examples/half_vertices.wang 和 examples/tests.test.wang 对应测试。

## 2. 验证

- [x] 2.1 Windows x64 复核格式、检查、VM/原生 binary_float 组和顶点示例、归档。
- [x] 2.2 独立对照半精度解码和舍入邻点，核验拒绝行为，记录进程退出和验证边界。
- [x] 2.3 严格验证 exchange-binary16-fields 和 stdlib-bytes。
