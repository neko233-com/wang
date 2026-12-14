# extensions — UFCS 扩展方法

## Purpose

> 范围：`value.method(args)` 在类型没有内置/用户方法时，回退解析到“首参数接收该类型”的模块级自由函数。
> 显式扩展使用普通注解和导入；解释器与 Cranelift 均需覆盖。R6–R7 已写待验。
> 不含：闭包、函数值、`extend Type { ... }` 声明块；这些仍是后续能力。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-declaration | 自由函数首参数作为接收者 | [implemented] |
| R2-resolution | 方法解析顺序与回退 | [implemented] |
| R3-visibility | 可见性与歧义 | [implemented] |
| R4-backends | 解释器与 Cranelift 扩展调用；Wasm 单列实验目标 | [partial] |
| R5-no-extend-block | 不引入 `extend` 块语法 | [implemented]（明确非目标） |
| R6 / R7 | 显式语言扩展插件、脚手架和 native 调用 | 已写待验 |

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

- 依据：`checker.rs::check_call` 的 `check_method` 之后调用 `check_extension`；`interp.rs` 的 `Res::Extension` 分支；`crates/wang-aot/src/lib.rs` 的 `Res::Extension` 分支。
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

### Requirement: R4-backends — 解释器与 Cranelift 的扩展调用 [partial]

本项 MUST 遵守以下行为与支持边界：

- 解释器：`Res::Extension` 求值接收者后拼到实参首位，调用目标模块函数。
- Wasm [experimental]：复用解释器，支持范围单独验收。
- Cranelift MUST 生成对解析后函数的直接调用，接收者作为第 0 个实参。
- Cranelift 的直接调用与裁剪见 R6；不承诺所有接收者类型。

#### Scenario: 原生编译扩展调用

- **WHEN** 用 `wang build-bin --backend native` 编译受支持的扩展调用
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

### Requirement: R6 — 显式导入的 Wang 语言扩展插件

用户 MUST 能用普通 Wang 包中的 `@extension` 或 `@extension("Alias")` 给已有接收者增加方法。声明必须是有接收者和 Wang 函数体的公开同步非泛型自由函数，最多一个注解，别名是单个合法非关键字标识符。函数上的非法声明报 E_EXTENSION_DECL。方法别名替代该函数的隐式 UFCS 名，原函数仍可限定调用，其他自由函数的 UFCS 保持原规则。仅自身和直接导入该模块的文件可用显式扩展；清单依赖、传递导入和导入别名不扩大可见性。

常规方法优先，本文件扩展优先于导入，同级冲突 MUST 报 E_EXTENSION_AMBIGUOUS 并给出可限定调用的候选。解释器、归档与 Cranelift 对支持类型复用已解析函数键，接收者及实参按顺序各求值一次；原生可达性包含所调用的实现而非整个插件，不依赖热更宿主。

#### Scenario: 用户扩展与别名
- **WHEN** A 直接导入 B，B 导入提供 `@extension("Tag") pub fn label(text: string)` 的 C
- **THEN** B 能调用 `text.Tag()`，A 不能，除非也直接导入 C。以别名直接导入两次仍只有一个候选。

#### Scenario: 冲突与解除冲突
- **WHEN** 两个直接导入的插件给同一类型添加同名方法
- **THEN** 点调用报告歧义，用户可通过模块别名加原函数名直接调用任一实现。

### Requirement: R7 — 扩展插件脚手架

`wang new` 和 `wang init` MUST 提供 `--template extension`，生成可作 path / Git 依赖的 Wang 库及调用示例测试。目标已存在时不得覆盖既有模板文件。旧热更模板保持独立。

#### Scenario: 创建并消费扩展包
- **WHEN** 用户创建模板，另一个项目声明并导入该依赖
- **THEN** 示例方法可按类型检查，显式 native 且关闭热更宿主时仍可调用。
