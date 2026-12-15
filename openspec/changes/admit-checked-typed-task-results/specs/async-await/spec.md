## ADDED Requirements

### Requirement: T1 Contextual owned typed task result

A typed launch MUST bind the declared result type of the resolved Wang worker, not infer a worker's identity or return from the destination. Its first scoped form MUST require explicit `Task<int32>`, preserve status-only `Task`, and return a value only after an authorized typed wait observes successful terminal completion.

#### Scenario: Root obtains the exact declared value from a scheduled worker

- **GIVEN** a direct checked async worker with an immutable int32 input and an int32 return, in an authorized one-shot VM source root
- **WHEN** `let pending: Task<int32> = Task.Launch(worker, input);` is evaluated and the local is awaited
- **THEN** the input evaluates once, the real scheduler executes the worker, and the root receives the exact terminal int32 value after owned handoff

#### Scenario: Failure or cancellation does not become an integer

- **GIVEN** a checked typed task whose scheduling is refused or whose worker fails or is cancelled
- **WHEN** its owner observes completion
- **THEN** no success payload is observable, the applicable refusal/failure/cancellation is distinct from an int32 return, and owned state is retired

#### Scenario: Existing status-only paths cannot erase async results

- **GIVEN** a value-returning async worker passed to an uncontextual launch, a status-only Task destination or a detached entry
- **WHEN** source is checked
- **THEN** it is rejected, and existing status-only launches still observe Boolean Join

### Requirement: T2 Typed task admission boundary

Source, archive and native consumers MUST either honor the checked typed-task route or refuse it before side effects. No legacy status path may consume the route.

#### Scenario: A consumer has no qualified typed executor

- **GIVEN** a typed task program intended for an unsupported archive, embed, watch/hot, native, mobile, worker waiting, or non-one-shot consumer
- **WHEN** the consumer validates its program
- **THEN** it rejects before initializer or capture effects, installation, task queueing or native emission
