## ADDED Requirements

### Requirement: Checked scalar Option inference through nested empty match results

An inferred match MAY retype a bounded nested result tree whose every leaf is checked intrinsic Option.None to one exact scalar Option layout agreed by its concrete siblings. Match nodes and empty constructor layouts MUST agree. Explicitly typed, nonempty, foreign, or conflicting values MUST retain ordinary checks. Subject and guard evaluation MUST remain unchanged.

#### Scenario: Nested empty arms and a wide payload share one layout
- **GIVEN** a nested match whose results are all intrinsic empty Options, and a sibling of type Option<uint64>
- **WHEN** the enclosing match is inferred
- **THEN** empty constructors and match results use that split layout without changing guard or subject effects

#### Scenario: Concrete or differently resolved values are not inferred as holes
- **GIVEN** a nested result containing a typed local, an explicit cast, or a same-named ordinary function
- **WHEN** a different Option layout appears in the enclosing match
- **THEN** the checker preserves its original conflict and type diagnostics
