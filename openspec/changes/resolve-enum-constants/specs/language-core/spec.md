## ADDED Requirements

### Requirement: Nominal integer enum constants
The checker MUST register all enum declarations before resolving signatures, require at least one explicitly valued variant, and reject duplicate names and values. The VM executing source, compatible VM hosts consuming source archives, and Cranelift native code MUST use the same signed integer representation for a resolved constant without executing its qualifier.

#### Scenario: Forward and imported access
- **WHEN** a function uses a later local enum or an exported enum through `alias.Type.Variant`
- **THEN** resolve the constant at the use site, preserve its module-qualified type through parameters and returns and display the declared integer value

#### Scenario: Closed type errors
- **WHEN** a variant is absent, a private enum is accessed across modules, an enum global has no initializer, or an integer or another enum is assigned to an enum
- **THEN** reject the program at check time; an instance cannot be used as the enum qualifier

#### Scenario: Hot scalar enum reload
- **WHEN** a preserved scalar enum no longer has the same type, member name and integer value
- **THEN** reject the swap without replacing the running module

## MODIFIED Requirements

### Requirement: R3-lex-keywords — 关键字集合 [implemented]

词法分析器 MUST 识别且仅识别以下关键字：

```
as async await break class continue else enum extern false fn for hot if
implements import in interface let new pub readonly return struct true val var wang while
```

- 依据：`crates/wang-core/src/lexer.rs`（`TokenKind` 映射与 `TokenKind::describe`）
- 约束：`wang` 是协程关键字，固定语法 `wang func fn(args);`；`func` 是上下文标记而非关键字；`go` MUST NOT 作为关键字。`self` MUST NOT 作为关键字，它是方法体内的隐式绑定名。
- 约束：`match` / `nil` MUST NOT 被当作关键字；它们当前是普通标识符。

#### Scenario: R3-lex-keywords 场景
- **WHEN** 解析顶层的 `hot var` 或 `enum`
- **THEN** 分别识别为热更全局声明或枚举声明，而非变量名。
- **WHEN** 解析 `let async = 1;`
- **THEN** 拒绝将关键字当作变量名。
