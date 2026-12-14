## ADDED Requirements

### Requirement: Authenticate bounded Unit repetition on Win64

The opt-in Win64 implementation SHALL bind a finite Unit range to its checked captured Task, signed induction spill, repeat allowance and optional lexical break without changing ordinary launches.

#### Scenario: Reuse a settled step

- **WHEN** a checked range revisits its selected completed step
- **THEN** registration uses the same frame with exactly one increment and one consumed allowance, never replaying the prefix or blocking a worker

#### Scenario: Converge from a checked break

- **WHEN** a certified guard exits on any permitted iteration, including a cancelled step
- **THEN** the index is not incremented, only its live bit retires and the final PC observes the original root binding

#### Scenario: Reject inconsistent proof or epoch

- **WHEN** the descriptor, bound, ownership, counter, break authority or selected edge is inconsistent
- **THEN** no unauthorized waiter is linked and only transferred owners are discharged once

#### Scenario: Fault or cancellation

- **WHEN** the iteration helper fails or cancellation of a waiting observer wins
- **THEN** convergence is not dispatched and unrelated target ownership is unchanged
