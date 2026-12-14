## ADDED Requirements

### Requirement: R13-fallible-task-panic — Checked Panic in a scoped worker

`Task.LaunchFallible` MUST link like `LaunchScoped` and reject unproven synchronous return paths at check time. An explicit Wang `Panic` in that worker MUST report one diagnostic, stop evaluating the worker and execute its supported cleanup; it MUST NOT terminate the process. Terminal failure MUST roll up without cancelling siblings. `IsFailed` MUST distinguish failure from cancellation, and failed `Join` MUST return false.

#### Scenario: A Panic in the first operand through recursion
- **GIVEN** a fallible scoped task calls a recursive helper as the first operand of a call
- **WHEN** an inner helper executes Panic
- **THEN** subsequent operands and all worker continuations are skipped, and the joiner observes failure without losing the process

#### Scenario: Closure includes a foreign or callback edge
- **GIVEN** a proposed worker can invoke a return path outside verified direct Wang frames
- **WHEN** normal checking resolves Task.LaunchFallible
- **THEN** checking rejects the unproven path before either backend can execute it
