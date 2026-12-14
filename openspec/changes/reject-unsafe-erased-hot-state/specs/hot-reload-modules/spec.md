## ADDED Requirements

### Requirement: Isolated erased hot-state snapshots
Erased bytes and JSON MUST use the same candidate snapshot as typed aliases of the same object. Immutable erased scalars remain preservable. Other erased shapes that cannot be isolated MUST report E_HOT_SCHEMA_INCOMPATIBLE with their slot path before candidate initialization. A rejected candidate MUST NOT modify the old supported snapshot contents.

#### Scenario: A candidate changes erased state then fails
- **WHEN** a candidate initializes against an erased bytes or JSON snapshot and then fails
- **THEN** the old project, reload counter, and bytes/JSON contents remain unchanged.

#### Scenario: Typed and nested erased aliases share a snapshot
- **WHEN** the same bytes or JSON object is reached through typed and erased hot slots including a nested field
- **THEN** a successful replacement publishes a single shared candidate copy and leaves all old references unchanged.

#### Scenario: Unproven erased shape
- **WHEN** a required migrated field contains an unsupported erased object
- **THEN** reject with its field path and E_HOT_SCHEMA_INCOMPATIBLE before running candidate initialization.
