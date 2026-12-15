## Why

A bare class name does not identify a declaration when two checked modules define it. Choosing the first sorted metadata key made the instantiated type depend on graph numbering.

## What Changes

- **BREAKING**: reject ambiguous bare names in `Reflect.New`. For a known target, use existing explicit construction such as `new left.Cell { a: 17 }` instead.
- Keep unknown-name handling, single-class defaults and read-only metadata behavior unchanged. No public key syntax or new backend operation.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `annotations-reflection`: require a unique class declaration before default construction.

## Impact

The shared constructor resolver serves the checker, VM and native compiler. Old source archives that recheck ambiguous literals receive the same diagnostic as source. No archive, ABI or record layout changes.
