## ADDED Requirements

### Requirement: Embed archive admission preserves checked member diagnostic paths

Cold or preserving ABI2 archive admission SHALL report a checked source failure using the existing compile status and diagnostic callback. If its first checked diagnostic identifies an archived member, the callback's sized path SHALL name that member. A non-source archive failure without a checked location SHALL retain an empty path.

#### Scenario: Candidate archive member fails checking

- **WHEN** a checked Embed engine receives an archive whose member fails source checking
- **THEN** the callback SHALL retain the member path and the existing formatted diagnostic message
- **AND** the application SHALL keep its installed generation and live result handles without running the candidate initializer

#### Scenario: Metadata fails archive admission

- **WHEN** the archive is rejected before a checked source diagnostic exists
- **THEN** the existing compile status and archive diagnostic message SHALL be reported with an empty path
