## ADDED Requirements

### Requirement: R3a-async-result — Protect the declared result of a named async function

For a resolved Wang free-function call the checker SHALL distinguish a synchronous declaration from an async declaration with either a unit result or a declared value type. It SHALL use the qualified declaration before any contextual widening, without changing the order or number of call operands. This is not a new start or await operation.

#### Scenario: A result would be lost at an untyped boundary

- **WHEN** a non-void async free function is used as a function value, or a direct call to it is the target of `wang func`, `Task.Launch` or `Task.LaunchWith`
- **THEN** checking SHALL report `E_ASYNC_RESULT_ERASURE` on that reference or call, identifying the declared result type

#### Scenario: Unit and direct calls remain distinct

- **WHEN** a direct call producing `int32` is assigned to an `int64` local, a synchronous function has the same short name in another module, or a unit worker is passed to `Task.LaunchResumable`
- **THEN** the declared async result SHALL remain `int32`, the synchronous declaration SHALL NOT be treated as async, and the unit worker SHALL still require the existing continuation proof
- **AND** a value-returning worker passed to `Task.LaunchResumable` SHALL retain the existing `E_TASK_RESUME_UNPROVEN` diagnostic
