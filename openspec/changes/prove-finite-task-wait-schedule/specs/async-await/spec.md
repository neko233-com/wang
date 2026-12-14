## ADDED Requirements

### Requirement: A counted resume PC supports a finite checked two-Task schedule

A checked counted range of at most eight signed iterations MAY select its leading Task Join using a statically proved induction predicate and two unguarded Boolean arms. Both arms SHALL be reachable and name distinct captured Task parameters with distinct authenticated handles. The schedule SHALL select one target per iteration on the existing PC, frame and scoped ticket without evaluating a predicate at registration.

#### Scenario: Repeated ready target before a separate pending target

- **WHEN** the finite schedule selects one gated Task twice and then selects a second gated Task twice
- **THEN** each epoch SHALL read only the selected Task result, the first delivery SHALL not wait on the unselected Task, and the continuation SHALL not occupy a worker during either true suspension or convergence waiting

#### Scenario: Inherited cancellation with a scheduled pending target

- **WHEN** an ancestor cancels a continuation presently waiting on one scheduled target
- **THEN** only that target subscription SHALL be removed, the continuation ticket SHALL drain without entering a later epoch, and the awaited targets SHALL retain their independent outcomes

#### Scenario: Refusal of an unproved predicate or malformed descriptor

- **WHEN** the predicate exceeds signed induction comparisons, Boolean logic and remainder by a positive literal, or the descriptor has invalid bits, bounds or target identities
- **THEN** the checker or native admission SHALL reject it before any frame is published, and existing fixed and parity descriptors SHALL retain their behavior
