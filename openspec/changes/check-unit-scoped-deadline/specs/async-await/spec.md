## ADDED Requirements

### Requirement: A scoped local deadline has one private observer and an independent root service

The isolated typed checker SHALL only admit the scoped local producer through one resolved callback in main, its ordered captures, one bound child start and a unique private observer transfer. It MUST distinguish the root service from the child-local timer even at the same duration. Owner cancellation MUST NOT authorize cancellation of that service.

#### Scenario: Scoped cancellation with an independent timer

- **WHEN** main has started its service and a scoped callback publishes the child whose own timer is parked
- **THEN** cancelling the scope drains the child and its timer without a Ready effect, restores the retained owner count and leaves the service available for its own explicit cancellation

#### Scenario: Untrusted or stale delivery

- **WHEN** a callback, captured argument, producer, observer, readiness predicate or cleanup order differs from the reconstructed evidence
- **THEN** typed admission fails without publishing a replacement observer, fabricating a Unit outcome or falling back to a blocking wait

#### Scenario: Root error cleanup has invocation-local authority

- **WHEN** the VM root returns an error before its normal service cancellation
- **THEN** any recovery is restricted to the actual handles issued to that invocation and preserves the initial error and unrelated timers
