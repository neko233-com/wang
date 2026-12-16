## Why

An exact same-stack Task-to-Bool helper can delegate through more than one
ordinary function before reaching a real Join. The oldest pending caller
operands were invisible to the terminal VM frame across that chain.

## What Changes

- Extend the existing checked bridge to exact Task-only forwarding bodies.
  Inspect immutable checked edges up to the existing VM call-depth budget.
- Carry real borrowed caller roots through normal named and structured
  invocations to the terminal Join, sharing one frame/graph budget.
- Preserve ordinary fallback for pure, cyclic and unproved call paths. This
  does not prove other routes wait-free or safe.

## Capabilities

### Modified Capabilities

- `async-await`: Check the retained caller chain at an exact ordinary Join.

## Impact

Windows x64 MSVC structured VM only. No new language syntax, native, worker,
parked continuation, or general dynamic-call semantics.
