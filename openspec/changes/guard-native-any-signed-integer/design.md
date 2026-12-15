## Context

The VM checks the actual dynamic value and rejects loss of range when recovering an integer. By contrast, an explicit already-typed integer conversion can wrap. Allowing all erased words through the ordinary typed cast would conflate those two operations.

## Goals / Non-Goals

Prove one local signed-literal case, including direct aliases and checked signed negation. This is not propagation across call boundaries, a new tag, general constant analysis, an unsigned conversion change, or a VM fallback.

## Decisions

1. On a normal local bind, use the already lowered value. Accept only a signed or erased integer literal, a checked negated signed literal, or a direct local with the same previously recorded SSA definition. Verify the original signed range and that coercion did not change the definition. Resolve aliases before entering the new binding.
2. Remember the function-local variable, SSA value and literal together. Reassignment discards the destination proof. A parameter, return, field, computed expression or new block parameter cannot acquire it by register width, inferred name, folded value or matching bits. No argument is evaluated again.
3. Validate the written builtin signed integer, the checked cast's integer operation and the literal's range. Use the same signed representability rule as the VM, before widening to a context type. Keep the existing wrapping path for explicit typed conversions.
4. Report `E_NATIVE_ANY_INT` at native lowering on uncertainty. The old raw integer pass-through arm was unreachable under the integer-target branch; remove it, without admitting unsigned or literal destinations.

## Risks / Trade-offs

This intentionally rejects some valid dynamic programs in native builds. Carry a typed integer through computation or use the VM when dynamic checks are required. The ledger exists only while building one function and is not a persisted identity, runtime type test or proof across backend boundaries.
