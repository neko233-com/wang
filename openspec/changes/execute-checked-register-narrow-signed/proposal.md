## Why

Checked signed 8-, 16-, and 32-bit helpers still keep their surrounding body outside the private register tier. Their signed semantics must not depend on how native code or the VM stores machine words.

## What Changes

- Admit same-width signed `int8`, `int16`, and `int32` computations through the existing width-exact register verifier and integer operation.
- Preserve signed ordering, overflow wrap, division and remainder of the signed minimum by minus one, and the existing divide-by-zero traps with their source locations.
- Verify actual source/archive register dispatch and a fresh Win64 PE. Do not admit implicit conversions, narrow unary operators, or narrower ranges.

## Capabilities

### Modified Capabilities

- `foundation`: extend the bounded private register path to signed narrow binary operations.

## Impact

W1 private register kinds and literal lowering, regression tests and existing IR capability scope/specs. No parser, checker, native backend, runtime C, archive format or public VM bytecode changes.
