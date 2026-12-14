## ADDED Requirements

### Requirement: R16-windows-consumer-pinned-snapshot — Portable state for a pinned Demo3D session

The opt-in Windows probe MUST use the existing record/schema and Embed call APIs to move explicitly selected Demo3D state between independent processes, with checked full source identities and a fresh owned session. It MUST distinguish its WNGR record from BES1, preserve binary64 values, and not mutate an incumbent on record or domain rejection. It is not a general gameplay snapshot format or production migration.

#### Scenario: A real game continues across independent Windows processes

- **WHEN** the pinned game advances, exports its typed snapshot and another Windows process restores a new session
- **THEN** its subsequent real frames match the writer's binary64 lanes and releasing the DTO does not invalidate the restored session
- **AND** truncated, future-version, different project/revision and domain-invalid records do not affect the independent incumbent's live state
