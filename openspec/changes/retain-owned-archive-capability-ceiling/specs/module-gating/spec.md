## ADDED Requirements

### Requirement: Explicit Rust archive owners retain the ABI2 capability ceiling

An explicit Rust owned native archive VM SHALL adopt the checked archive's effective module ceiling during cold installation, with or without a watcher. Its watched replacement SHALL preserve or narrow the installed ceiling, or fail with `E_HOT_RELOAD_POLICY_WIDEN` before candidate initialization without changing the live generation.

#### Scenario: Individually valid replacement widens the current owner

- **WHEN** a successfully checked replacement requests additional modules or removes the ceiling of an already restricted owner
- **THEN** the VM SHALL refuse the replacement before candidate initialization and keep the existing program, hot state, and ceiling

#### Scenario: A narrower checked image is installed

- **WHEN** a checked replacement narrows an installed owner's ceiling and commits
- **THEN** subsequent offers SHALL be checked against that narrower ceiling, not against the broader initial archive
