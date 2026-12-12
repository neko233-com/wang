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

## Impact
CLI、测试选择、内置清单、文档与回归用例；不改现有合法程序含义。
