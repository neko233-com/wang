## ADDED Requirements

### Requirement: T14 Lexical execution prefix

VM、Cranelift 和原生调用保留分析 MUST 使用同一个保守的已检查语句执行前缀。直接 return、已解析循环跳转或确定执行这些转移的普通词法块终止所在区域的继续求值；转移本身、操作数和清理仍保留。源码检查和 IR 查询继续使用完整语句。此规则不推断分支条件、循环是否执行或短路表达式。

#### Scenario: Call only after a definitive lexical transfer
- **WHEN** a call to an excluded module exists only in the suffix after such an unconditional lexical transfer
- **THEN** it does not retain a function or reject the native artifact; the artifact still excludes that module's bytes.

#### Scenario: Potentially live branch, return value, or initializer
- **WHEN** a reference remains an eligible continuation or is needed by a return operand or module initializer
- **THEN** the existing native retention and exclusion checks still apply.
