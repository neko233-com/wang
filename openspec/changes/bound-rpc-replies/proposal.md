## Why

现有 RpcClient.call 采用固定 16 MiB 回复上限，不能表达只需要八字节结果的调用预算。遇到不完整的回复会 Panic，未主动清理客户端；同一客户端重复 close 还会把已移除的句柄再次交给 Net.Close。

## What Changes

新增有限额、可区分本地检查与协议失败的 call_limited，以及客户端关闭状态；超预算或提前 EOF 时先释放已无法继续按帧使用的连接。原 call 的正常返回值、协议和错误文字不变。

## Impact

仅涉及 server.wang、内置 server 手写测试、docs/server.md、stdlib-server 规范与本变更。使用本机回环，不增加服务端功能、宿主原语、网络协议或外部依赖。
