## Why

WAV 片段、PNG 行、分帧消息和跨行图集共用 `binary.copy`。旧实现即使已检查整个窗口，也逐字节读取和写入大块数据。

## What Changes

- 对合法的完整 16 字节块用 Wang 自有 Simd.Load / Simd.Store 按值搬运，保持原有重叠方向和零至十五字节收尾。
- 追加非对齐、紧邻边界、重叠与拒绝后重试的可执行约束，记录真实消费者的成本与折衷。

## Capabilities

### Modified Capabilities
- `stdlib-bytes`: 原始拷贝的完整窗口及不越界的分块规则。

## Impact

仅 `crates/wang-core/stdlib/binary.wang`、对应测试、`docs/binary.md`、本变更与主规范。不改消费者、公开签名、编译器或运行时。
