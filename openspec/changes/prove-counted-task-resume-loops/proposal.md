## Why

The checked Task continuation graph handled branches and nested regions but rejected every loop that could suspend. A small literal range provides a finite, provable same-PC recurrence without unrolling or a second scheduler.

## What Changes

- Accept one top-level signed literal range 0..N with N from 1 through 8 and one leading checked Task join in the iteration body.
- Verify one same-PC repeat edge and an immediate outer convergence; independently bound rearm at runtime and retire the induction slot on exit.
- Reuse the existing scope, ticket, cancellation and frame cleanup. Dynamic/zero/out-of-range, nested, multi-await, or early-transfer loop shapes still fail during ordinary check.

## Capabilities

### Modified Capabilities

- async-await: a checked bounded suspending range.

## Impact

The checked graph and its VM/Cranelift consumers, private native selector metadata and freestanding runtime object. No public frame ABI, ordinary loop semantics, or additional target validation.
