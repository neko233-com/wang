## MODIFIED Requirements

### Requirement: R2-sync-eval — v0.1 确定性同步求值：不切线程、不挂起 [implemented]（截至 2026-12-06 22:10 构建实测）

除 R8 显式续体的受检挂起点外，普通 `await expr` MUST 立即同步求值：解释器与代码生成均把 `Await(inner)` 按普通内层表达式求值；不切换线程、不挂起执行流、不注册回调、不分配 Future 对象。

- 依据：检查器生成 `await.sync`，VM 与 Cranelift 消费同一单操作数指令，均不创建任务。
- 约束 1（强制）：v0.1 的同步 `await` MUST NOT 被描述为异步或并发原语；`await` 在此阶段不产生独立执行流。
- 约束 2：需要新执行流时使用 [`../coroutines/spec.md`](../coroutines/spec.md) 的 `wang` 语句或受支持的 Task 启动接口；普通 `await` 不启动执行流。
- 约束 3：求值结果与直接调用被 await 的函数一致；嵌套 `await` 逐层同步返回，无挂起点。

#### Scenario: R2-sync-eval 场景
- **Given** `async fn fetch_score(id: i32) -> i32 { let base = await identity(id * 10); return base + 7; }`，**When** `await fetch_score(player.id)` 同步求值，**Then** `score = 427`（42×10+7），全程在当前线程顺序执行，不新增线程。
- **Given** 普通函数调用或现有 Task 启动方式，**When** 代码中出现 `await`，**Then** 该表达式不会注册休眠帧或分配池化状态对象。
