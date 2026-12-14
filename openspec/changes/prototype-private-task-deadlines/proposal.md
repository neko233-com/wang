## Why

Ordinary SleepMs holds its worker, and existing Wang resumable workers can only register on an already-authenticated Task. Before adding a checked timer entry, prove that a monotonic deadline can complete an ordinary scoped Task record and feed the exact existing VM and native continuation lifecycle.

## What Changes

- A private bounded deadline queue and one lazy reactor per scheduler/runtime with ordered dispatch, cancellation notification, and idle shutdown.
- Test-only VM and freestanding Win64 wiring creates Task records and verifies that existing scoped completion, suspension and process drain consume them.
- No parser, checked public builtin, compiler runtime binding, or production COFF change.

## Capabilities

### Modified Capabilities

- async-await: runtime-only deadline foundation, not shipped Wang language syntax.

## Impact

Isolated Windows prototype and focused test harness only. The next stage must explicitly gate language, compiler, hot/hosted/cross-platform handling and end-to-end resource parity.
