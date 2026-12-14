## ADDED Requirements

### Requirement: Archive watcher acknowledges a committed reload only

The CLI archive watch path MUST emit `[wanglib] unload old + install new` only after the VM accepts and commits the matching checked candidate at the restartable-main safe point. Checking bytes and enqueueing a candidate MUST NOT imply a successful install.

#### Scenario: A well-typed compatible candidate fails during initialization
- **WHEN** an archive with the existing hot scalar state shape stages a new initializer that fails normally
- **THEN** the CLI MUST report rejection without an install notice for that candidate
- **AND** the existing scalar state and old program MUST continue serving in the same process

#### Scenario: A later legitimate edit successfully replaces the code
- **WHEN** a subsequently watched archive commits
- **THEN** the CLI MUST emit exactly one install notice for that archive and keep the live scalar across the transition
