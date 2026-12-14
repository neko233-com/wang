## ADDED Requirements

### Requirement: Independent checked conditionals compose in one continuation graph

An explicitly resumable Wang Task MAY compose multiple independent top-level suspending if/else regions within the existing static site and spill limits. Each region SHALL record both checked arm edges and its immediate convergence in one finite acyclic graph, retaining the same Task scope and pending ticket.

#### Scenario: Opposite choices before two independent convergences

- **WHEN** two checked predicates select different pending targets
- **THEN** each predicate SHALL execute once, only its selected arm SHALL register and run, and only identically initialized outer slots SHALL reach its convergence. Neither pending arm SHALL hold a worker.

#### Scenario: Second condition fails or its arm is cancelled

- **WHEN** a second checked condition aborts or its selected stage is cancelled
- **THEN** existing frame-owned outer slots and current step locals SHALL be cleaned, and the subsequent convergence SHALL not execute after failure or winning cancellation.

#### Scenario: Graph or lexical scope exceeds the bounded proof

- **WHEN** a ninth static await is present, nesting or looping would suspend, or a branch would escape its proved lexical shape
- **THEN** ordinary Wang check SHALL refuse compilation without blocking fallback.
