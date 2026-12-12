# Proposal

## Why

旧计划把多次不同构建的测试数当作固定分母，路线图还将 0.1 标成当前版本。需要以 1.0.0 为基线，让维护者能区分版本号、已有能力、阻断项和候选资格。

## What Changes

- 对照 workspace、CLI、既有规格与实跑结果，列出逐能力缺口、优先级、依赖、验收和证据。
- 统一计划、语言参考与双语 README 的版本口径，校正 CLI 规格中过期的示例数字。

## Capabilities

无行为增量（`skip_specs: true`）。沿用 `tooling-lsp` R1 的 `CARGO_PKG_VERSION`、`distribution` R6/R7 和 `parity`；清单中的未来行为各自另提变更。

## Impact

文档和验证记录；不改语言语义、CLI、包格式、ABI、源码、构建脚本、独立库或版本标签，不发布。
