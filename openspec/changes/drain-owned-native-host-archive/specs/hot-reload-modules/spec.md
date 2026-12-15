## ADDED Requirements

### Requirement: Owned Rust native-plugin archive completion

An explicitly opted-in Rust native-plugin runner MUST report only its own completed watcher and Wang worker boundaries.

#### Scenario: Scoped initial installation fails

- **WHEN** the explicitly owned archive runner cold-installs a checked native-plugin archive
- **THEN** direct or indirect Wang worker admission during its initialization is refused before creating its job or timer, with a diagnostic to move the operation to main
- **AND** the original cold-load failure remains primary and no watcher has been started by that load
- **AND** legacy C archive entries and unrelated VM cold initialization are not switched to this role

#### Scenario: The owned archive runner returns

- **WHEN** a valid once run finishes, or a watched run has finished and its owner has stopped and joined that watcher
- **THEN** the idle VM is consumed and its own accepted workers are joined before reporting its completion
- **AND** watcher startup or terminal errors do not mask an already reported primary failure
- **AND** this result does not authorize releasing a containing DLL or attest external services or caller-thread state