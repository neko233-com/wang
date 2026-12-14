## Why

Literal folding does not remove a direct call, even when a proved pure
single-expression function receives only compile-time scalar inputs.
The native compiler can reuse the existing checked integer operations for
this case without a second general evaluator.

## What changes

- Evaluate a small subset of already checked `@Pure` scalar calls.
- Use an explicit step/depth budget and replay existing checked arithmetic.
- Emit a real native scalar constant only on success; never run host operations.
- Preserve the original program and runtime failure behavior on refusal.

## Impact

F5 changes the compiler's expression emission only, plus a private shared
checked-IR helper. Nothing changes in source syntax, the VM, call checking,
module initialization, runtime ownership, native ABI, or CLI query schemas.
