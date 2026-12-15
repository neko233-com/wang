## Why

A pair of independently owned references fits the existing 16-byte value carrier. The old scalar-plus-owner construction could fail before any strong member was acquired. A second strong field adds a real partial-construction edge; raw word copying or reuse of the old single cleanup would lose a reference.

## What Changes

- Add exactly one private, non-generic, two-field layout: two Arc<int64> members. Keep the scalar-plus-Arc layout and its logical fingerprint.
- Prove each slot at the constructor, copy, whole-local store and borrowed read. Count ownership by field, not by handle identity.
- Stage a successfully acquired first owner until construction commits. A recoverable failure cleans the prefix before existing lexical cleanup. Overwrite and lexical exit release the current fields in reverse declaration order.
- Preserve all placement exclusions and the 16-byte bound. No new syntax or storage permission.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `foundation`: second supported non-POD local layout.
- `ownership-memory`: independent counts, prefix rollback and reverse field release.

## Impact

Shared value layout, checked transfer and read plans, VM values and Win64 lowering. No C runtime change, external API, exported owner, new wire identity, mutable field, heap-array or suspension support.
