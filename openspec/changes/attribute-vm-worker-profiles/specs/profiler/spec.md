## MODIFIED Requirements

### Requirement: R4-worker-aggregation — 跨 worker 共享 sink 聚合 [implemented]

解释器 MUST 将函数样本写入派发该工作的 VM profile，并保持每个已接纳任务的 profile 归属。

#### Scenario: R4-worker-aggregation 场景

- **WHEN** 4 个 `wang func worker(...)` 任务各调一次 `compute`，在全采样模式下执行 `wang pprof --json`
- **THEN** `m0::worker` 与 `m0::compute` 的 `calls` 均为 4、`m0::main` 为 1、`samples = 9`
- **AND** `wang-pprof/1` 既有字段不变，按 `main` / `worker-<index>` 标签提供计数

#### Scenario: 同一进程的 VM profile 隔离

- **WHEN** 两个 VM 启用了独立 profile，或另一个未启用 profile 的 VM 也提交任务
- **THEN** 普通任务、分离任务和延续任务的既有函数样本只写入接纳时的 profile，后代沿用此归属，且每次函数调用从入口到返回使用同一个记录目标
- **AND** 未启用 profile 的任务不记录样本，重新启用一个 profile 不改变先前已接纳工作的归属
- **AND** 这项规则不新增延续体的直接计时，不改变低层手动全局记录接口。
