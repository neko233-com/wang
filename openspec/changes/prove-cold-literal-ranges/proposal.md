## Why

A cold initializer that reaches a small ordinary `for` range currently loses its constructive facts even when the bounds and executed statements are provable. That also prevents later initializers from proving a concrete receiver and Boolean guard.

## What Changes

- Extend the existing cold-prefix proof to checked exclusive signed `int64` ranges with direct literal bounds, within a per-root limit of eight iterations.
- Preserve the checked order, the separately scoped induction binding, early function returns, and first premature-read attribution.
- Keep unsupported bounds, jumps, effects and budget exhaustion unproved. Add no runtime feature, new integer coercion or general loop interpreter.

## Capabilities

### Modified Capabilities

- `language-core`: bounded synchronous cold-prefix facts through small checked ranges.

## Impact

A newly proved early read uses the existing `E_GLOBAL_INIT_ORDER` diagnostic. Ordinary loop execution and the handling of unproved calls do not change.
