## Why

PNG 的 IDAT 和分块校验器都走纯 Wang CRC。旧通用异或每轮只处理四位，两个非负余数也用有符号除模。实测 128×128 RGBA8 的 8 次完整编码中，仅同字节量的 IEEE 校验就与总用时同量级。

## What Changes

- 每轮处理一整个字节，沿用当前 16×16 异或表和 256 项多项式余数表。
- 固化两种多项式的窗口、合并、重置与常量工作集约束。
- 记录同一 CLI 的交错配对数据、原生产物尺寸与内存计数，独立复核多个消费者。

## Capabilities

### Modified Capabilities
- `stdlib-checksum`: 增量工作集上界及完整窗口、后缀的数值证据。

## Impact

归属仅 `crates/wang-core/stdlib/checksum.wang`、同目录 `tests/checksum.test.wang`、`docs/checksum.md`、主规范和本变更。无需新包、宿主原语、API 或旧调用者迁移。不改 Adler-32 或 PNG。
