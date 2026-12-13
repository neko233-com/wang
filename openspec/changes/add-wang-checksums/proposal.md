## Why

文件分块与消息批次需要校验原始字节，不应引入数据库、网络栈或宿主协议库。

## What Changes

内置 checksum 提供两种 CRC 和 Adler-32，以及状态复用和按序合并。

## Capabilities

### New Capabilities
- `stdlib-checksum`: 纯 Wang 增量校验

## Impact

内置包登记、文档、示例、策略及多后端回归。
