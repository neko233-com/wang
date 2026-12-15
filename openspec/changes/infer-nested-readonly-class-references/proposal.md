## Why

Checked readonly generic classes can hold scalars but cannot yet compose another independently checked generic reference. A tile pair should be able to group cells from different modules without losing their identity or copying them.

## What Changes

- Infer one level of closed, scalar-only inferred readonly class references.
- Keep exact declared parameter order, existing scalar keys, at most two slots and the shared 64-instance limit.
- Use existing checked reference fields and direct getters, with no ABI, layout or runtime change.

## Impact

- Affected spec: type-system-generics (bounded R8 extension).
- Further nesting, dynamic erasure, reflection, explicit generic type arguments, constraints, async and host transport remain unsupported.
