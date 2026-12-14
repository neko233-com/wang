## Why

**P03 · W1 编译器重构候选，后续所有权协议未激活。** 设计基线 `a785a608a9ce3c242d5d950dd219d8a39a3798e0`（Windows x64 MSVC）。已有 [普通参数分类](../plan-ordinary-task-captures/proposal.md) 能区分借入和移动，却不能证明后续实参失败时谁回滚。三轮私有试验分别观察了原生测试用例、挂接子任务和 Arc 释放，不能把不同编译器与私有运行时的结果拼成正式验收。

## What Changes

- 将 [单次交接](../design-owned-task-invocation-handoff/proposal.md) 与 [失败调用域](../quiesce-failed-root-invocations/proposal.md) 接入同一生产调用链：静态计划回答“这次启动要释放什么”，动态票据回答“本例何时可以安全结束”。
- 首批只重构现有 Win64 `Task.Launch` 的受检参数计划并让现有发射器消费。后续分别验证统一交接、用例域、挂接、计时器和续体，再评审默认启用。
- 不合并试验分支，不增加另一种启动入口，不改变语言、公开 ABI、运行时对象、CLI、缓存、现役规格或默认行为。本提案不计生产完成度。

## Capabilities

### Modified Capabilities

- `coroutines`：为 R2/R4/R6/R10–R12 提议 Win64 迁移验收门；不重复改写 R4，观察句柄与 [记录回收](../design-task-observer-retention/proposal.md) 另验。

## Impact

W1 从 `ea3d742` 迁移 `wang-aot` 的既有分类器和调用点，补编译器单测及 `wang-cli` 默认 PE 对照。VM 只作为对照。后续运行时与原生测试调用域另行验收。独立 PE 的致命退出、其他平台和外部消费者不在此批准范围内。
