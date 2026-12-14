## Context

Assertions are statically resolved builtins. The VM used independent name dispatch while Cranelift emitted a generic process/test failure and the closed-graph proof maintained a third name whitelist. Existing task failure recording provides dynamic opt-in, a stable diagnostic, and supported cleanup in both backends.

## Decisions

- Resolve one typed assertion descriptor from a checked call, with either one Boolean operand or two equality operands. Both backends evaluate left-to-right once; an earlier operand error produces its own failure and prevents the later operand and assertion failure.
- Keep structural equality and the native equality subset intact. Ordinary VM comparisons retain their detailed operand diagnostics. When the currently running task opted in, both backends report the same reason once and use the existing failed exit without modifying ordinary assertion/test reporting.
- Use the typed descriptor in the closed-graph proof. Do not broaden resumable tail restrictions; its assertion ban remains checked at source even if a branch would not execute.
- Verify complete Windows PE and VM runs for the three reasons, operand traps, asynchronous status, live sibling, leaked ownership and explicit negative cases.

## Non-goals

General exceptions, erased comparison semantics, existing ordinary task assertions, resumable proof expansion, and native runtime/C ABI changes.
