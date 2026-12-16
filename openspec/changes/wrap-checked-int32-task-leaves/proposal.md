## Why

An otherwise valid checked Int32 worker had to prove every step never overflowed for any capture. This rejected ordinary wrapping computations at signed boundaries despite the existing source VM's integer semantics.

## What Changes

- Admit bounded checked Int32 worker expressions with signed wrap after every supported arithmetic operation.
- Apply the same width before subsequent operations in the worker's sealed Win64 lowering, rather than reinterpreting a wide terminal carrier.
- Leave task eligibility, old Bool observation and ordinary untyped task arithmetic unchanged.

## Capabilities

### Modified Capabilities

- async-await: arithmetic admitted inside an existing checked Int32 typed leaf.

## Impact

No change to standalone targets beyond the previously admitted Win64 typed route, nor to grammar, worker count, cancellation, result API, ABI, or archive admission. Source and native evidence are pending.
