## Why
主线已移除 Wang 到 C++ 转译，但 build-bin 默认还可能用 VM 包掩盖原生工具链故障。稳定推送必须按同一个构建契约验证实际产物。

## What Changes
默认严格走 Cranelift，删除自动回退。显式 VM 包、.wanglib 与原生包保留各自语义和产物类别。

## Capabilities
### Modified Capabilities
- build-profiles: 默认原生、显式 VM 与失败边界。

## Impact
旧的 auto 调用改为原生或显式 VM。CLI、AOT 错误、双语文档和回归同步。
