## ADDED Requirements

### Requirement: Staged Rust request configuration

The opt-in configured Rust host MUST publish checked code and a validated read-only configuration together for future admissions.

#### Scenario: In-flight request retains the selected pair

- **WHEN** the owning host commits a compatible code and configuration pair while a prior request is active
- **THEN** that request keeps its original checked graph and copied configuration scalars
- **AND** a later request uses both new inputs, with no inherited live VM or record object

#### Scenario: Fixed typed binding and refusal

- **WHEN** a candidate is prepared for the already bound stable symbol
- **THEN** the host MUST independently validate the code, exact WNGR1 record and complete checked configuration schema, and bind only bool or int64 values via the fixed numeric IDs and parameter slots
- **AND** malformed data, incompatible declarations, a changed binding contract or a stale source proposal cannot publish
- **AND** field renaming or reordering does not rebind a numeric ID or infer a memory layout

This role neither migrates data nor fills missing fields, exposes the
record class to Wang request code, or changes the stateless, archive or
C host paths. No request can write back to its configuration.
