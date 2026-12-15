## Why

The documented `let boxed: any = 42; let n = boxed as int;` works in the VM but the native integer-target branch rejects every erased source. Treating the word itself as proof would be incorrect, even when the register sizes agree.

## What Changes

- Allow recovery from an in-range signed literal held by the same local SSA definition, including direct local aliases.
- Report `E_NATIVE_ANY_INT` for other native signed recoveries. Require the written destination to fit before contextual widening, not merely the final storage type.
- Keep normal typed narrowing and the existing string, class and interface proofs separate.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `type-system-generics`: define the proven native signed-integer subset of the partial `any` contract.

## Impact

Cranelift lowering, focused regression sources and language reference only. No frontend, VM, runtime, object layout, ABI, metadata, package or public API changes. No general native runtime tagging.
