## ADDED Requirements

### Requirement: Ordinary checked VM Task wait forms

For an already eligible ordinary checked VM wait, `Task.Join(task)`, `task.Await()` and `task.Join()` SHALL use the same local Bool parking and delivery path. Admission SHALL require the checked nominal Task parameter and the existing shape and scheduler authority; unsupported paths SHALL retain existing behavior. This change SHALL NOT expose typed waits.

#### Scenario: Recognize the same checked local Bool wait

- **WHEN** the existing ordinary scheduler and launch admission accepts a function which only binds the checked local Task wait and sends its Bool to the original output channel
- **THEN** the static join and the nominal zero-argument method await SHALL release the dispatch slot and use the same one-shot suffix as the method join
- **AND** successful target retirement SHALL deliver true once.

#### Scenario: Keep cancellation and owner closure distinct

- **WHEN** a legitimately parked target is cancelled
- **THEN** its observer SHALL deliver false once through the existing suffix.
- **WHEN** the owning scope closes before delivery with the peer still live
- **THEN** it SHALL remove its link, suppress the send, and leave the peer's own execution and cancellation state alone.

#### Scenario: Reject unsupported split shapes without changing their behavior

- **WHEN** the Task projection, ordinary two-instruction proof, launch, scheduler authority, or caller entry does not qualify
- **THEN** it SHALL NOT gain parking admission from these spellings
- **AND** the previously supported execution or rejection SHALL remain unchanged. Native AOT, watch, and embed do not acquire admission through this change.
