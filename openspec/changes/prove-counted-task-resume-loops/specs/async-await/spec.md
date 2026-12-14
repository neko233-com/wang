## ADDED Requirements

### Requirement: One checked literal range may repeat a continuation PC

A checked resumable Wang worker MAY use one top-level signed literal range 0..N, where 1 <= N <= 8. The iteration SHALL begin with one checked captured-Task join, and the range SHALL be followed immediately by a checked outer convergence join. The graph SHALL use one bounded self-edge and reuse the same logical ticket. The immutable induction slot SHALL advance after successful completion, and SHALL be retired when the range exits.

#### Scenario: A repeat crosses the runtime queue

- **WHEN** a checked iteration has completed and more trips remain
- **THEN** the same stage SHALL rearm once without retaining an iteration-local value or holding a worker while its target is pending.

#### Scenario: Fault or inherited cancellation wins

- **WHEN** an iteration faults or its parent cancels before repeat delivery
- **THEN** the existing clean-up SHALL run and no later iteration or convergence SHALL execute.

#### Scenario: Unproven range

- **WHEN** a bound is dynamic, empty or above the limit, a loop is nested or repeated in source, or its body requires additional suspension or early transfer
- **THEN** ordinary checking SHALL reject it without falling back to a synchronous await.
