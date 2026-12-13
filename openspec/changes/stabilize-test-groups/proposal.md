# Proposal

## Why
原生按镜像名清理进程、忽略并行度和文件内过滤，漏测仍可能成功。格式化遍历遇环崩溃，内置包目录与注册表不一致。

## What Changes
按文件路径分层分组，两端共享发现，提供严格验收、隔离并行、十万以下可扩展的万例回归集。修复遍历，核验内置包及后端缺口。

## Capabilities
### Modified Capabilities
- `testing-runner`：分组、严格模式、并行与覆盖。
- `tooling-lsp`：目录格式化防环。
- `parity`：内置清单与后端证据。
- `language-core`、`stdlib-bytes`、`stdlib-crypto-parity`、`stdlib-sync`：全局状态、字节、摘要尾块和同步原语。
- `aot-wang2cpp`：MSVC 路径与相对输出目录。
- `json-order`、`stdlib-server`、`ownership-memory`：有序键和转义、回环 RPC、整数句柄的生命周期。

## Impact
CLI、内置包、解释器和 Windows x64 Cranelift。checker.rs 保留有序 JSON 与所有权实参的具体类型，影响检查器、解释器和代码生成车道。RPC 请求限 1 字节至 16 MiB，超限拒绝；有序 JSON 严格拒绝无效输入。
