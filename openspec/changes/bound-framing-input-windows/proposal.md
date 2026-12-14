## Why

库存更新使用有余量的打包缓冲。旧入口需要调用者先复制实际写好的字节，再把读取范围切成新缓冲，否则 `next` 会正确但不合场景地把整个剩余容量当作已收到的消息。让读写双方显式传入有效范围，避免把未用区当成协议数据。

## What Changes

- 增加带源偏移和字节数的三种分帧写入入口，允许同缓冲重叠。
- 增加能跨片接续的 `Decoder.next_window`。调用范围错误可以修正；真实流数据失败仍须终止。
- 让库存示例只用一个固定发送包，不再对输入做 Slice，保留原输出。

## Capabilities

### New Capabilities

无新增包或原语。

### Modified Capabilities

- `stdlib-framing`: 固定缓冲的有效区与跨块消费边界。

## Impact

仅 `crates/wang-core/stdlib/framing.wang`、`tests/framing.test.wang`、`examples/stock_delta.wang`、`docs/framing.md`、stdlib-framing 规范与本记录。旧线格式、公开字段、调用方式、server、网络和底层运行时不变。
