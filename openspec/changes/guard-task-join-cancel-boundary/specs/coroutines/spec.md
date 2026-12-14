## ADDED Requirements

### Requirement: R14-task-join-cancel-delivery — Cooperative join return boundary

Task Join, its instance Await alias, and static Task.Join MUST observe cancellation of the caller before delivering a result, including for an already-terminal target. A live caller joining a failed or cancelled target MUST receive false and continue normally. Synchronous await of a Join call MUST preserve this boundary, without introducing a suspension or wakeup ABI.

#### Scenario: Cancellation before task result delivery
- **GIVEN** an expression cancels its own worker before evaluating Join as a later operand
- **WHEN** Join waits or reads an already available result
- **THEN** the cancelled worker runs supported cleanup without consuming the result or evaluating later expressions
