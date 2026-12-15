## ADDED Requirements

### Requirement: Inspect an ordinary archive's checked scalar interface

An opt-in bounded ordinary server ABI2 query SHALL recheck the supplied archive and require exact agreement of reachable source files and package edges, without installation or execution. It SHALL report archive-local public scalar signatures with ordered parameter types, distinguishing wire requirements, checked capabilities, and baked policy. It SHALL refuse an unproven source closure without a partial interface.

#### Scenario: Ordinary archive remains distinct from native trimming

- **WHEN** the user checks a self-contained ordinary archive without the loose project
- **THEN** the query reports its actual checked source graph and scoped signature types under archive-local paths
- **AND** it does not infer native retention or install either artifact

#### Scenario: The input cannot supply a complete checked graph

- **WHEN** the input is outside the supported ordinary scope or the source graph cannot be proved from its contents
- **THEN** the query reports an error with no partial interface and does not run the archive
