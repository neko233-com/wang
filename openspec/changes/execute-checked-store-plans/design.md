## Context

The syntax of an expression does not identify its place: a dotted identifier can be an import qualifier or an effectful field receiver. Compound assignment intentionally evaluates an effectful place once to read and once again to write.

## Decisions

- The checked function body retains one Store with the destination type, explicit Update, source expression IDs, and a checked place category. A borrowed Place exposes only the actual location operands.
- Shared StoreValue orders read and RHS evaluation; it never caches base or index values between the old-value read and store. A failure before the write phase skips its location side effects.
- Native preserves local unique string optimization after checking the matching operand type and binding; it must not replace a general typed computation based on syntax alone. Runtime representation and ordinary address expressions remain backend-specific.

## Boundaries

This does not prove borrow lifetimes or unify exceptions, general expression code generation or native runtime cleanup.
