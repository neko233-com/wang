## Why

W25（`c72c3cb`）已有同步首错退出边和结果行分隔，但 Win64 原生测试仍先输出本例结果，再无条件等整个进程的任务。若 worker 在等本例稍后才会打开的门，而初始化或本体已失败，下一行开门代码不会执行。即使还有别的任务在跑，全局 pending 也回答不了“本例能否安全重用测试状态”。

## What Changes

- 本次仅提出设计。细化[普通任务交接 W3](../unify-win64-task-invocation-ownership/design.md)和[可恢复入口失败](../quiesce-failed-root-invocations/proposal.md)，不将隔离实验当作生产验收。
- W3a：生成的真实测试入口覆盖全局初始化和本体。同步首错一次封闭当前域，以域票及通知回执判静止；终态通知和执行清理分别确认，防止父线程先退时提前重用状态。
- W3b：区分本例失败可继续与文件必须停止；只统计实际回执，保留原诊断，真实子进程须预先归属私有 Job 并受硬截止约束。
- 本提案不改默认选项、现有 ABI、COFF、CLI、独立程序、VM、其他平台或语言语义。未证明整张调用图时拒绝私有域协议，不将未知调用偷偷切回旧路径。

## Capabilities

### New Capabilities

无。只细化下列能力的待实现条款。

### Modified Capabilities

- `coroutines`：区分创建域、父子关系、外部观察者与物理执行计数；明确定向撤销和双条件归还。
- `testing-runner`：明确原生测试首错、继续/停止、真实执行前缀和进程边界。

## Impact

后续候选只涉及 `crates/wang-aot/src/{lib.rs,ordinary_task.rs,runtime.c}`、`crates/wang-cli/src/native_test.rs` 和各自的 Windows 局部验证。计时服务、续体及最终切换另设门槛，参见[设计](design.md)与[验收清单](tasks.md)。
