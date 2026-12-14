## MODIFIED Requirements

### Requirement: R6-mock — mock 注册表与接口替身 [partial]

`Mock.Set(name, value)` / `Mock.Get(name)` / `Mock.GetI64(name)` / `Mock.GetBool(name)` / `Mock.Has(name)` / `Mock.Clear()` SHALL 提供按名称替换的测试值注册表，每个测试 VM 独立；未注册或类型不符 MUST 报错。接口替身通过真实类/假类实现同一 `interface` 完成。

- 依据：`builtins.rs` 的 `mock.*`、`Vm` 的 `mocks` 表、`examples/mock.test.wang`
- 约束：注册表只替换显式读取的 mock 值，不自动改写函数调用。
- 约束：自动 mock 生成需要闭包/函数值，仍为 `[planned]`。
- 约束：各编译后端 MUST 实现相同的注册表与错误行为，未支持的后端（例如 wang2cpp）必须显式拒绝，不得静默生成不可用二进制。自举目标见 selfhost-subset S37。

#### Scenario: R6-mock 场景
- **Given** `Mock.Set("player", "Neko")`，**When** `Mock.Get("player")`，**Then** 输出 `Neko`；`Mock.Clear()` 后 `Mock.Has("player")` 为 `false`。
- **Given** `examples/mock.test.wang` 中的 `Greeter` 真实类/假类，**When** `wang test examples/mock.test.wang -j 2`，**Then** 3 passed。
