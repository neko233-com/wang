## 1. 包与消费

- [x] 1.1 确认 stdlib-minstd 的显式状态、跳步、失败不提交和消费计数契约。
- [x] 1.2 编写 crates/wang-core/stdlib/minstd.wang 及 tests/minstd.test.wang。只在 builtin_packages.rs 登记该源。
- [x] 1.3 同步 examples/replay_spawns.wang、examples/tests.test.wang、docs/minstd.md、docs/stdlib.md、docs/libraries.md 和 libraries 目录索引。

## 2. 局部证据

- [x] 2.1 核实注册、效应、局部 VM/原生用例和实际回放示例（含归档）。
- [x] 2.2 对照独立整数参考、极大跳步、失败后重试和原生分配计数，记录限制。
- [x] 2.3 严格验证本变更与 stdlib-minstd 规范，复核自有进程退出。
