## ADDED Requirements

### Requirement: Retire the terminal Task parent notification link

A scoped Task MUST contribute its outcome to its parent exactly once, after it becomes terminal. An already completed Task MUST NOT retain its consumed parent notification link. Active descendants MUST retain ancestor and inherited cancellation behavior. This retirement does not reclaim any registry entries or change any Task outcome.

#### Scenario: A completed leaf is observed while its parent is still running

- **GIVEN** a normal three-level scope with a channel-held leaf
- **WHEN** the leaf completes, its parent joins an alias and remains gated, and all tasks are later drained
- **THEN** live parent links go from two to one to zero and terminal parent links stay zero in the private Windows probes
- **AND** ordinary source VM and default PE agree on the successful alias, inherited cancellation, child failure aggregate and immutable late Cancel behavior.