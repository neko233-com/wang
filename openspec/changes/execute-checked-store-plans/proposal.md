## Why

Statement control and ordinary calls already share executable plans. Stores still rediscover destination kinds and compound-operation order in both backends, risking differences on aliased and effectful locations.

## What Changes

- Lower checked assignment targets into explicit local/global/field/index places and a typed store value plan.
- Both backends distinguish a plain RHS evaluation from read-old-value, evaluate RHS, compute and re-locate. The documented repeat-locator behavior is retained.
- Carry destination classification from checked symbol resolution and keep imported globals separate from object fields.

## Impact

W2 IR, VM, Cranelift, and existing CFG projection. No syntax, type-checking policy, source-evaluation order, storage ABI or ownership mode change.
