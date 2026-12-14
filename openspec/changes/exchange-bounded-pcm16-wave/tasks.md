## 1. 生产实现

- [x] 1.1 确认 stdlib-wav 的格式子集、窗口、限额及失败契约。
- [x] 1.2 编写 crates/wang-core/stdlib/wav.wang 与 tests/wav.test.wang；仅在 builtin_packages.rs 登记源。
- [x] 1.3 同步 examples/clip_channel.wang、examples/tests.test.wang、docs/wav.md、docs/stdlib.md、docs/libraries.md 和 libraries 索引。

## 2. 局部验证

- [x] 2.1 检查登记、Windows x64 VM/PE 消费组和归档示例。
- [x] 2.2 以独立 Python wave/struct 对照样本、帧和头字段，核查进程退出及限制。
- [x] 2.3 严格验证 exchange-bounded-pcm16-wave 和 stdlib-wav。
