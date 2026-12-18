## ADDED Requirements

### Requirement: Explicit stock two-slot typed group terminal

The ordinary Win64 x64 MSVC fresh source executor SHALL accept a single `Task.JoinAll(a, b)` immutable binding only for the two original `Task<int32>` launches in the same direct main, in launch order.
The two workers SHALL have the existing checked plain int32 leaf shape with exact literal arguments.

#### Scenario: Both workers succeed

- **GIVEN** two original launches return distinct int32 values
- **WHEN** `Task.JoinAll` observes both exact retired successes
- **THEN** the immutable result has those values in launch order regardless
  of retirement order, and the one-shot owner joins its original worker pool

#### Scenario: The second slot posts hard while the first is pending

- **GIVEN** both offers were admitted and the second slot proves a hard
  terminal while the first slot still owes retirement
- **WHEN** its exact retired packet posts first under the group gate
- **THEN** the original second launch is reported as the failure, no list
  or suffix is produced, and the root closes/drains its same worker scope

#### Scenario: Two failures do not replace the primary

- **GIVEN** both workers fail
- **WHEN** the original retired notices post in either serialized order
- **THEN** only the first published hard notice is primary; later notices,
  cooperative cancellations and drain debt cannot replace it
- **AND** this does not define wall-clock ordering of worker instructions

#### Scenario: Reject a group outside the original checked region

- **GIVEN** a repeated, aliased, reordered or foreign ticket, a dangling or
  additional launch, a mutable result, or a nonstock executor
- **WHEN** `Task.JoinAll` is requested
- **THEN** it fails before it can mint an execution grant

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** The terminal SHALL yield one `ReadOnlyList<int32>` of length two in launch order only after both original worker packets prove retirement and success.
- **AND** The only following source operation in this bounded form SHALL be a closed int32 return using both exact projections.
- **AND** Existing FIFO, explicit cancellation, and untyped scoped-tree semantics SHALL remain unchanged.
