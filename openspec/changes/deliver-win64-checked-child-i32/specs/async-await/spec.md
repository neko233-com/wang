## ADDED Requirements

### Requirement: Deliver one checked signed child through the native scheduler

The isolated typed compiler's default Windows x64 self-linked backend SHALL queue the checked producer on the existing scheduler and SHALL deliver exactly one nominal Ready(int32), Cancelled or Failed to its still-live caller. It SHALL NOT use synchronous Join or a user-visible second launcher.

#### Scenario: Success at either registration order

- **WHEN** the signed child reaches final completion before or after its caller parks
- **THEN** the caller consumes the same signed value exactly once at its authenticated await and neither argument nor body is replayed

#### Scenario: A descendant fails during the drain

- **WHEN** a result was staged but a descendant remains live and later fails
- **THEN** nothing is published before drain and failure outranks cancellation, without delivering the staged result

#### Scenario: Cancellation is not a placeholder

- **WHEN** the child is cancelled while its caller stays live
- **THEN** the caller observes Cancelled without any signed value

#### Scenario: Caller cancellation and capacity rejection

- **WHEN** caller cancellation unlinks a parked observer or admission rejects the child after transfer
- **THEN** both ownership pins retire exactly once, the cancelled observer cannot continue, and rejection executes no leaf body but publishes Failed

#### Scenario: A route or binding is not the checked one

- **WHEN** the producer, operand, site or layout does not match, or a hosted override requests the checked plan
- **THEN** compilation fails without executing a fallback or emitting a purported supported executable
