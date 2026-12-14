## ADDED Requirements

### Requirement: Lazy int32 operand at the second serial start

Only the second start of a certified two-child consumer MAY take a
conditional int32 argument. That argument SHALL be a checked boolean
match with exactly the two distinct literal patterns, no guard and
closed pure scalar operands. The start and its subsequent await SHALL
remain common to both paths.

#### Scenario: The dead arm would fail

- **WHEN** the subject selects one branch and the other would divide by zero
- **THEN** the subject and selected result are evaluated once and the unselected result is not evaluated
- **AND** only the selected int32 enters the one newly admitted child

#### Scenario: The selected expression fails

- **WHEN** a valid first delivery has been consumed and the selected result traps
- **THEN** the caller fails before creating a second child, preserving the first marker exactly once and releasing the old observer
- **AND** failure does not become a fabricated task outcome

#### Scenario: A stale or wider selector is offered

- **WHEN** the selector is on the first launch, is not the exact typed boolean partition, contains a call, or differs from the checked lexical trace
- **THEN** it cannot authorize either site using the old certificate
- **AND** the two static arms share a first-cut live union, subject to the existing ten-local bound
