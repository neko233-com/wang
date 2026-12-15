## ADDED Requirements

### Requirement: Typed early returns from an admitted native scalar range

Inside an already admitted Win64 scalar range, verified int64 return edges SHALL terminate with their own checked result. A selected return SHALL skip later body operations, the range latch, and the post-range result. The accepted-iteration cancellation poll and its typed stop edge SHALL remain unchanged. Loops or results outside the existing range proof SHALL keep their prior lowering before emission.

#### Scenario: Two checked guards return distinct scalar results

- **WHEN** the admitted loop selects a normal return in either of two guards
- **THEN** it returns that guard's checked scalar value without entering the latch or post-range exit
- **AND** an unselected guard does not evaluate its return expression.

#### Scenario: The existing range proof ends or does not apply

- **WHEN** the loop exhausts, breaks, or its accepted iteration requests cancellation
- **THEN** its existing post-range result or typed cancellation result remains distinct from an in-body return.

#### Scenario: A returning loop has no verified native range plan

- **WHEN** a loop lacks the required latch, has an ownership obligation, or otherwise falls outside the existing slice
- **THEN** native lowering uses the previous path before emitting any graph instructions.
