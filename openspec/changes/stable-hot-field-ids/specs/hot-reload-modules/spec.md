## ADDED Requirements

### Requirement: R5e-stable-field-ids — Explicit field identity declarations

Ordinary checking MUST validate `@WangSchema(id = "...", version = ...)` on a nongeneric class, `@WangField(id = ...)` on each field and repeatable class-level `@WangReservedField(id = ...)`. Marked classes support only bool, scalar integers and floats, string, bytes and JSON fields.

#### Scenario: Ordinary checking rejects an invalid declaration
- **WHEN** a declaration uses an unsupported field type, malformed, misplaced or duplicate annotations, duplicate schema or field IDs, overlapping active and reserved IDs, or field metadata without an opt-in class
- **THEN** ordinary checking MUST reject that declaration with `E_HOT_SCHEMA_INVALID`

#### Scenario: Ordinary checking accepts the stated ID bounds
- **WHEN** a schema ID is a project-unique string of 1–128 ASCII letters, digits, '.', '_' or '-', and version and field IDs are positive uint32 values
- **THEN** these values satisfy the basic ID and version requirements

### Requirement: R5f-stable-schema-preflight — Version and tombstone validation before initialization

A preserving VM load MUST compare marked declarations by logical module identity and class name, even without live instances. It MUST reject incompatible schema generations with `E_HOT_SCHEMA_INCOMPATIBLE` before evaluating candidate initializers. A cold load starts a fresh schema history.

#### Scenario: Reject incompatible schema version or shape changes
- **WHEN** a candidate removes or renames a marked class, changes its schema ID or the type of a retained field ID, toggles schema mode on an existing class, downgrades the version, or changes field names, active IDs or reservations without increasing the version
- **THEN** the VM MUST retain the previous project and values without evaluating candidate initializers, even if no instance exists
- **AND** changing only field declaration order MUST be allowed without a version bump

#### Scenario: Retire field IDs permanently for the installed schema
- **WHEN** a candidate removes an active ID without reserving it or removes or reuses a reserved ID from the installed declaration
- **THEN** the preserving load MUST be rejected before candidate initialization

### Requirement: R5g-stable-field-migration — Migrate hot values by stable ID

Opted-in hot objects MUST retain values by field ID and drop retired IDs. Only new IDs receive safe defaults. Reuse the existing transactional snapshot and aliases. Legacy classes keep name-based migration. This is not a persistence format, a package/ABI identity, a custom conversion hook or native machine-code replacement.

#### Scenario: Rename a retained field and retire another ID
- **WHEN** a new checked archive renames or reorders a retained field with the same ID, increases the version, tombstones a removed ID, and adds a new ID
- **THEN** the new field spelling reads the retained value, the old ID is dropped, and only the genuinely new ID receives a safe default

#### Scenario: A compatible candidate later fails during initialization
- **WHEN** initialization writes through aliases to renamed candidate fields and then fails
- **THEN** the previous project remains installed and its old values remain unchanged
