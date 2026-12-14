## ADDED Requirements

### Requirement: Bounded Windows deadline Tasks feed the ordinary completion protocol

Task.AfterMs SHALL accept a checked int32 duration from zero through 60000 in supported ordinary code and return a scoped Task. Windows x64 MSVC VM and self-linked PE SHALL use one lazy monotonic reactor per runtime, no worker lease per timer, and no timer-specific continuation frame. At most 256 timers SHALL remain active. Explicit hosted, unsupported targets and hot modes SHALL be refused.

#### Scenario: Deadline readiness and bounded admission

- **WHEN** ordinary Wang creates zero and positive deadline Tasks and awaits their completion via Join or an authenticated resumable capture
- **THEN** success SHALL be delivered through the existing terminal outcome, and an admission beyond the bounded queue SHALL return a failed Task without creating a timer worker

#### Scenario: Late cancellation after an earlier notification was consumed

- **WHEN** a timer is linked to a cancelled scope after its earlier cancellation notification was consumed and an unrelated older deadline is still pending
- **THEN** registration SHALL wake the reactor for that cancelled child, and it SHALL finish exactly once without waiting for the unrelated deadline

#### Scenario: Unproved input or unsupported execution route

- **WHEN** the argument lacks a concrete int32 type or is a known out-of-range constant, the call is in a prohibited context, or the selected mode lacks the timer reactor
- **THEN** checking, build preflight or VM load SHALL explicitly refuse the operation without a blocking fallback
