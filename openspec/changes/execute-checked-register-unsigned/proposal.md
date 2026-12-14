## Why

Checked unsigned gameplay counters, masks and indices can already run in Wang and native Cranelift, but their helper signatures keep them out of the private register executor. Admit exact same-width scalar operations without guessing an implicit conversion or interpreting a high bit as signed.

## What Changes

- Add exact `uint8`, `uint16`, `uint32` and `uint64` register kinds for canonical scalar words.
- Use the existing checked integer computation width, arithmetic trap path, ordered scalar calls and lexical control flow. Keep unsupported conversion in the structured executor before effects.
- Verify actual source/archive register dispatch and fresh Win64 PE parity.

## Capabilities

### Modified Capabilities

- `foundation`: private register execution of exact-width unsigned computations.

## Impact

W1 Wang private register lowering, proof and VM dispatch, related host/language tests, existing IR capability description, docs and specs. No shared cast, checker, Cranelift, C runtime, public bytecode or archive-format changes.
