## Context

The existing [contextual integer rule](../infer-contextual-generic-integers/specs/type-system-generics/spec.md) already selects an integer width by type-parameter ordinal. `ExprKind::WideInt` requires a concrete unsigned 64-bit context at its first check; representing it as signed `LitInt` would lose the magnitude.

## Decision

Record the inert leaf's position and ordinal while checking ordinary operands once in source order. In the existing inference pass check that leaf once, with the slot's concrete `uint64` if present and no hint otherwise. Never take the anchor from the result, a fixed formal, another ordinal, an earlier specialization, or an expression inside the deferred operand.

The checked literal lowers to the normal unsigned 64-bit constant, including an all-ones bit pattern. Existing exact concrete-operand checks, declaration order, instance budget and private call targets remain authoritative. No deferred invocation or argument reordering enters executable IR.

## Scope and rollback

The implementation owns only `checker/specialization.rs`, the narrow integration test and the Wang fixture. The existing two `Pick` modules are read-only controls. Reverting this change restores early literal rejection without invalidating a runtime or serialized layout.
