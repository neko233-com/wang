## Why

CSV 读取器成功关闭后本应重复返回成功空批，却会在一次应被拒绝的 `feed` 后把结束结果改为失败。这与调用方的 EOF 检查、CSV 文档及 framing 的对应语义不一致。

## What Changes

逾期的 `feed` 仍返回原 `finished` 诊断和位置，但不修改已成功的结束结果。真正的解析、截断和限额失败保持粘性。

## Impact

纯 Wang `csvstream` 读取器，CSV2、CSV 文档及目标用例。无运行时、权限、CLI、ABI、包格式或其他库改动。
