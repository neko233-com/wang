## ADDED Requirements

### Requirement: S14-rpc-admission — 单次请求与响应预算

`RpcClient.call_limited(payload, max_reply_bytes)` MUST 在发送前依次检查已关闭、响应预算不在 0 至 16777216、请求大小不在 1 至 16777216，分别返回 `closed`、`invalid_limit`、`invalid_request_size`。参数错误未发送请求，原连接可重试。成功的 RpcReply 含 ok=true、空 code、完整 payload 及回复字节数 length。空回复合法。失败时 ok=false、payload 为空，length 是已知的响应头长度字段值，未收齐头时为 -1。

#### Scenario: 参数更正后复用连接

- **WHEN** 对同一客户端依次传入负预算、空请求及预算恰等于正常响应字节数的合法请求
- **THEN** 前两次不发送数据，第三次返回完整响应；预算只限制回复，不限制原协议范围内的请求大小。

### Requirement: S15-rpc-cleanup — 不能恢复帧边界时关闭

收齐头后 MUST 在分配响应载荷前检查预算。超出时立即关闭客户端并返回 `reply_too_large`，不得把剩余响应误当成下一帧。正常 EOF 导致头或载荷不完整时，分别关闭并返回 `truncated_header` 或 `truncated_reply`。通过同一 RpcClient 及其别名重复 close 必须无害，is_closed 反映封装的关闭状态。原 call 保留成功输出和原有帧错误诊断；不改变 Net.Close 原语或把宿主 I/O 异常伪装为协议状态，不自动重放。

#### Scenario: 正常回复超过调用方预算

- **WHEN** echo 收到四字节请求，调用方只允许三字节回复
- **THEN** 返回 reply_too_large、length=4 及空载荷；原客户端后续调用报告已关闭，其它连接仍可正常使用。

#### Scenario: 对端提前结束

- **WHEN** 正常回显请求中，对端只写出部分头或写完头但未写完整个载荷便正常关闭
- **THEN** 不能交付部分载荷，原客户端不可继续收发，重复关闭不再触碰底层句柄。
