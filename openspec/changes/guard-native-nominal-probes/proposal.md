## Why

The checker and VM distinguish classes with the same display name and test the exact interface a class implements. Native code already knows the identity of some locally constructed objects for a checked downcast, but cannot answer the preceding nominal query. Reading a type tag from an arbitrary erased value is not a solution.

## What Changes

- Project a unique literal class or interface selector against one proven constructor definition in the current check. A direct local alias is usable only while it is that exact SSA value.
- Preserve operand evaluation and module pruning, including a proven negative answer. Keep existing cast eligibility independent.
- Report unsupported dynamic probes during native lowering. No new runtime kind, project ID syntax, metadata table operation, automatic VM fallback or ABI change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `type-system-generics`: describe the native, provenance-restricted subset of nominal probes.

## Impact

The core reflection module owns the declaration projection. The native reflection module owns lowering and compiler-only checks; the main AOT builtin switch only forwards. One Windows consumer reuses the two existing order modules. No checker, interpreter, resolver policy, linker, C or host changes.
