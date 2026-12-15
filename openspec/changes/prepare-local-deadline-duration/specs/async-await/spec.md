## ADDED Requirements

### Requirement: A checked start local prepares one continuation deadline

The Windows checked resumable deadline entry MUST allow one immutable int32 local before the producer. Its initializer MUST use only checked int32 literals, int32 captures, negation, addition, subtraction or multiplication. The local MUST be the direct duration operand, evaluated once in the start and not saved in the suspended frame. Synchronous Join and other waits MUST remain unchanged.

#### Scenario: A waiting frame yields its worker
- **WHEN** the local feeds one same-scope Task.AfterMs immediately followed by its checked await
- **THEN** the pending continuation retains no worker, and the existing terminal delivery resumes only that await once.

#### Scenario: Closing the scope while the prepared deadline is pending
- **WHEN** the owning root closes while the frame is pending on the prepared deadline
- **THEN** cleanup cancels the frame and its deadline without executing the continuation tail, using existing ownership and first-error rules.

#### Scenario: Unsupported start local
- **WHEN** the prologue would use a second binding, mutation, unsupported arithmetic or a read of the local outside its exact duration operand
- **THEN** checking rejects the resumable route before execution; no synchronous fallback is granted.

#### Scenario: A dynamic duration lies outside the existing range
- **WHEN** the evaluated duration is outside the existing Task.AfterMs bounds
- **THEN** the real deadline reports its existing Failed outcome without registering a timer; joining it through the continuation preserves the ordinary false projection and aggregate failure.
