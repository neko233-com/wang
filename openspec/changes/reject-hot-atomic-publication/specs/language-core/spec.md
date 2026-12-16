## ADDED Requirements

### Requirement: Hot VM initialization does not publish atomic mutations

Checked ordered atomic allocation, stores and read-modify-write operations MUST fail with `E_HOT_RELOAD_UNCOMMITTED_SYNC` during provisional hot initialization, after checked operand evaluation but before registry insertion or mutation. Atomic loads during that phase and ordinary cold or post-commit operations retain their existing ordering and behavior.

#### Scenario: A rejected candidate would write to the incumbent atomic cell

- **WHEN** a replacement initializer attempts a release store to a preserved incumbent atom
- **THEN** the VM reports the atomic operation and the incumbent atom and active checked graph remain unchanged

#### Scenario: A replacement only observes the atom before publication

- **WHEN** the initializer reads the incumbent atom with acquire ordering
- **THEN** the read is permitted and ordinary writes are available once the candidate commits
