## Why

Wang 没有第一类可恢复错误联合；已有 JSON 错误信封和 Panic 不是同一机制。已有 inline Optional 切片提供可共享的类型、判别位和惰性匹配路径。

## What Changes

- 提供最小 `Result<int32, int32>`：`Result.Ok(value)` 和 `Result.Err(error)` 都携带完整有符号 32 位值，可在普通 Wang 同步函数中传递。
- 复用一个 checked 标记联合模型、匹配计划及边界规则；`Result.Ok(value)` / `Result.Err(error)` 可绑定当前臂内只读载荷。
- native/VM 不为 Result 求值分配独立堆对象。两端保留 0、INT32_MIN 和 INT32_MAX 在成功或失败分支的准确值。

## Capabilities

### Modified Capabilities

- `language-core`: 首个紧凑的可恢复 Result 类型，保留现有 Option 行为。

## Impact

不改变 stdlib、宿主/C ABI、对象、热更新、容器和异步。不提供一般 Result 泛型或错误传播语法。
