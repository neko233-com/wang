# extensions — UFCS 扩展方法

## Purpose

> 范围：`value.method(args)` 在类型没有内置/用户方法时，回退解析到“首参数接收该类型”的模块级自由函数。
> 不含：闭包、函数值、`extend Type { ... }` 声明块；这些仍是后续能力。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-declaration | 自由函数首参数作为接收者 | [implemented] |
| R2-resolution | 方法解析顺序与回退 | [implemented] |
| R3-visibility | 可见性与歧义 | [implemented] |
| R4-backends | 解释器 / wasm / wang2cpp | [implemented] |
| R5-no-extend-block | 不引入 `extend` 块语法 | [implemented]（明确非目标） |

## Requirements

### Requirement: R1-declaration — 自由函数首参数作为接收者 [implemented]

扩展方法 MUST 声明为普通自由函数：第一个参数是接收者类型，后续参数是调用参数。

```wang
fn greet(player: Player) -> string {
    return "hi " + player.name;
}
```

- 依据：`checker.rs::check_extension` 只接受 `mN::name` 形态的自由函数（key 恰有一个 `::`）。
- 约束：第一个参数类型 MUST 能接受接收者；不匹配的函数不参与候选。
- 约束：扩展函数在运行期就是普通函数，接收者作为第 0 个实参传入。

#### Scenario: 调用扩展方法

- **WHEN** 调用扩展方法
- **THEN** 首参接收调用对象。

### Requirement: R2-resolution — 方法解析顺序与回退 [implemented]

`value.method(args)` MUST 按以下顺序解析：

1. 类型的内置方法（`List` / `Map` / `Set` / `Queue` / `string` / `json`）。
2. 结构体用户方法 / 接口方法。
3. 扩展函数回退。

- 依据：`checker.rs::check_call` 的 `check_method` 之后调用 `check_extension`；`interp.rs` 的 `Res::Extension` 分支；`codegen.rs` 的 `Res::Extension` 分支。
- 约束：扩展函数不得覆盖同名内置方法；要覆盖必须换名或改内置表。
- 约束：调用语法与普通方法一致，不引入 `::` 或额外关键字。

#### Scenario: 存在适配的实例方法和扩展

- **WHEN** 存在适配的实例方法和扩展
- **THEN** 优先命中实例方法。

### Requirement: R3-visibility — 可见性与歧义 [implemented]

- 当前模块的扩展候选优先。
- 其他模块的候选 MUST 是 `pub`；非 `pub` 不参与。
- 同优先级候选多于一个时 MUST 报 `ambiguous extension method ...`，不得静默选第一个。

#### Scenario: 同优先级扩展候选冲突

- **WHEN** 同优先级扩展候选冲突
- **THEN** 报告歧义。

### Requirement: R4-backends — 解释器 / wasm / wang2cpp [implemented]

本项 MUST 遵守以下行为与支持边界：

- 解释器：`Res::Extension` 求值接收者后拼到实参首位，调用目标模块函数。
- wasm：同解释器，单线程执行。
- wang2cpp：生成目标函数调用，接收者作为第 0 个实参。
- `build-bin`（Cranelift）当前不支持 `Type::Struct` / `List` 等，扩展方法随类型能力一并受限；不得声称已覆盖。

#### Scenario: 用 wang2cpp 编译扩展调用

- **WHEN** 用 wang2cpp 编译扩展调用
- **THEN** 接收者作为第一个实参。

### Requirement: R5-no-extend-block — 不引入 `extend` 块语法 [implemented]

本项 MUST 遵守以下行为与支持边界：

当前不提供 `extend Type { ... }` 声明块，也不提供 Kotlin 的 `fun Type.method()` 声明语法。扩展只通过自由函数首参数约定声明。

- 理由：现有 AST/parser/checker 无 `extend` 关键字；UFCS 已能提供一致的调用体验，且不增加语法面。
- 若未来引入 `extend` 块，必须先改本规格与 parser/AST/checker，并保持与 UFCS 的解析优先级一致。

#### Scenario: R5-no-extend-block 场景
- **Given** `fn shout(text: string) -> string { ... }`，**When** 调用 `"wang".shout()`，**Then** 返回 `WANG!`。
- **Given** `fn greet(p: Player)` 与 `class Player { name: string; }`，**When** 调用 `p.greet()`，**Then** 接收者作为首参传入。
- **Given** 同一类型同一方法名有两个同优先级扩展，**When** 编译，**Then** 报歧义诊断。
