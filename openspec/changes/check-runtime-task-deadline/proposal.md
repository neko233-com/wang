## Why

The verified literal-only deadline Task cannot use a duration from an ordinary game/config computation. A direct native trap for a bad computed duration would tear down a standalone process from legacy Task.Launch, while the VM only logs an ordinary worker error. The operation must instead produce an explicit, inspectable scoped failure on both supported executors.

## What Changes

- Accept a concrete checked int32 expression, evaluate it once, and preserve a checker diagnostic for known out-of-range constants.
- Return an already-failed Task for a computed out-of-range value without starting or enqueuing a timer.
- Expose the immutable typed int32 reason through Task.DeadlineFailureCode, separate from queue exhaustion and service unavailability.

## Capabilities

### Modified Capabilities

- async-await: runtime int32 timer durations and explicit deadline admission failure.

## Impact

Windows x64 MSVC VM and default self-linked PE with the existing opt-in restrictions. No ordinary task trap redesign, per-timer worker, general async, non-Windows, hosted or plugin change.
