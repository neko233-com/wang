## 1. Fixed-width integer writes

- [x] 共享窗口、数值范围和写入实现，同时保留原 write 接口语义。
- [x] 覆盖 1–8 字节、有符号两端、无符号最高位、空窗及无部分写入。
- [x] 验证受影响的 Windows VM、原生测试、格式与本次 OpenSpec 变更。见[局部证据](verification.md)。
