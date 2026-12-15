## 1. Contract and implementation

- [x] 1.1 核对数值字面量、普通运算、写回契约和共享文件归属。
- [x] 1.2 统一五种复合更新的数值操作数检查，保留已有合法写回和非数值诊断。
- [x] 1.3 补充正常路径独立金值与只检查的拒绝矩阵。

## 2. Focused acceptance on Windows x64 MSVC

- [ ] 2.1 运行 `cargo test --locked --offline -j 2 -p wang-cli --test compound_numbers -- --nocapture --test-threads=1`，记录真实 CLI、冷归档、PE、输出摘要和子进程退出。受控私有目标，默认运行时，无后端覆盖。
- [ ] 2.2 运行 `openspec validate check-compound-number-operands --strict` 和 `openspec validate type-system-generics --type spec --strict`；仅验变更与对应规范。
- [ ] 2.3 根据经过核验的实际范围补证，列明未覆盖项。
