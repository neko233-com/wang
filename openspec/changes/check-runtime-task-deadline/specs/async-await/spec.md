## ADDED Requirements

### Requirement: Computed timer durations return explicit bounded admission outcomes

Task.AfterMs SHALL evaluate one concrete checked int32 expression exactly once. The checker SHALL refuse known out-of-range constants. A computed value outside 0..60000 SHALL return an already-failed scoped Task without a deadline ticket or reactor start, rather than trapping or taking a blocking fallback. Task.DeadlineFailureCode SHALL return the immutable int32 code for its target's own deadline failure.

#### Scenario: Valid computed endpoints

- **WHEN** an ordinary function provides a runtime duration of 0 or 60000
- **THEN** it SHALL be admitted subject to the existing capacity and cancellation protocol, without scheduling an extra worker

#### Scenario: Computed invalid duration in an ordinary worker

- **WHEN** an ordinary Wang task observes an out-of-range runtime duration
- **THEN** the timer SHALL be immediately failed with code 1 and Join SHALL return false; the current worker may continue. Scope failure SHALL aggregate, but an ancestor SHALL NOT acquire the child's code

#### Scenario: Failure reason differs from capacity and service errors

- **WHEN** a timer is rejected due to capacity or an unavailable service
- **THEN** its reason SHALL be respectively code 2 or 3; successful, cancelled, pending and ordinary Task records SHALL have code 0 if they have no own deadline failure
