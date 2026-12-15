## Why

A Rust host can keep a reference to an installed value after reading
`Vm::globals()`. Preparing a preserving replacement must report an
unavailable snapshot as a normal load refusal, including when formatting
an incompatible object's label.

## What Changes

- Use fallible reads for the existing detached snapshot types.
- Keep the state path and ordinary migration error envelope. Do not wait
  for access, clone an alternative graph or run an initializer on refusal.
- Keep shared readers and the existing alias cache compatible.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: retained snapshot reads during VM preparation.

## Impact

Only the Rust VM preserving migration path and focused tests. No syntax,
ABI, layout, archive, permissions, native code or shared handle changes.
