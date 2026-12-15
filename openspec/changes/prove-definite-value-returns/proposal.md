## Why

A synchronous factory can return a fully constructed object on every reachable
path but still get “may reach the end” solely because its last statement is
`if (true)` or `while (true)`. Requiring a dummy object after that statement
masks the distinction between an impossible path and a real missing result.

## What Changes

- Keep the existing structural return rule first. Where it fails for a plain
  module function, follow the already supported side-effect-free Boolean facts.
- Track fallthrough separately from a lexical break. A next iteration is never
  a return proof. Retain the same function-span diagnostic when proof fails.
- Type-check all operands, constructors and match arms, including dead code.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `type-system-generics`: require values on all *reachable* return paths and
  document which paths the checker can prove.

## Impact

A narrowly defined set of previously rejected functions can check. No syntax,
editor grammar, layout, ABI, interpreter, archive or native code generation
change. This does not establish general nullable types or arbitrary termination.
