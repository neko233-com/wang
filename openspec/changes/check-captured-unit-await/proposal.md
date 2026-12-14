## Why

The produced int32 child proves the start-step protocol, but not how an ordinary async call suspends on a Task supplied by the caller. A ready/cancel race can appear to work while resuming twice, blocking a worker or retaining its Arc.

## What Changes

- In the existing isolated compiler only, check a Unit observer that receives an existing Task. Use the normal captured-target path instead of a produced-child or timer start step.
- Migrate the 100-iteration race as an additional test input. Keep the original explicit-launch fixture as a control.
- Require exhaustive terminal matching and reject aliases, hidden work in captures, extra awaits and unverified tail operations.

## Capabilities

### Modified Capabilities

- `async-await`: one ordinary direct call, one captured Unit await, status or guarded Arc observation.

## Impact

The isolated VM, Win64 lowering and archive recheck must consume the same proof. No flag default, public launcher, archive version, release claim or production source changes follow from this test.
