## Why

An int64 return context currently reaches both int8 parameters of `a + b`.
It turns a narrow operation into a wide one before the checker records the
instruction. Introducing a temporary can therefore change the answer.

## What Changes

- Keep typed scalar integers at their independent widths until the arithmetic
  rule selects the common width. Apply result widening after that step.
- Preserve integer literal context, explicit widening, narrow-destination
  errors and signed/unsigned rejection.

## Capabilities

### Modified Capabilities

- `foundation`: stepwise wrapping under a wider integer consumer.

## Impact

Only the expression checker changes in production. Code depending on implicit
pre-widening should cast an operand to the desired width. No new instruction,
machine backend, ABI, syntax, runtime or archive format.
