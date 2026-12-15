## MODIFIED Requirements

### Requirement: R10-stmt — 语句集合 [implemented]

块内 MUST 支持：`let`、`var`、赋值与复合赋值（`= += -= *= /= %=`）、表达式语句、`if/else`、`while`、`for v in a..b`、`break`、`continue`、`return [expr]`、裸块。

- 依据：`crates/wang-core/src/ast.rs`（`Stmt`、`AssignOp`）、`parser.rs`
- 约束：`for` MUST 只支持 `变量 in 起..止` 形式（左闭右开），MUST NOT 支持 for-each。
- 约束：语句分隔符 `;` MAY 省略，但 MUST NOT 因此改变语义。
- 约束：`if`、`else if` 和 `while` 的完整条件 MUST 用圆括号包裹。仅包裹部分运算对象或调用的实参不满足要求。对其余语法正确但缺少外层括号的条件，解析器 MUST 报 `E_CONDITION_PARENS`，范围从条件首个词法单元到末个词法单元，不含关键字和块。合法分组不得改变短路、求值顺序或类型检查。

#### Scenario: R10-stmt 场景
- **Given** `for i in 1..4 { total += i; }`，**When** 运行，**Then** `total` 增加 `1+2+3`。
- **Given** `for x in xs { }`（`xs` 为 List），**When** 检查，**Then** 报语法诊断（不支持 for-each）。

#### Scenario: 整个条件必须位于一对配对的圆括号内
- **WHEN** 解析 `if (a) {} else if ((b) && c()) {}` 或 `while (a || b) {}`
- **THEN** 接受这些语句，并按普通表达式规则检查条件是否为 `bool`。
- **WHEN** 解析 `if a {}`、`else if ready() {}` 中的条件或 `while (a) && (b) {}`
- **THEN** 分别在 `a`、`ready()`、`(a) && (b)` 报 `E_CONDITION_PARENS`。
