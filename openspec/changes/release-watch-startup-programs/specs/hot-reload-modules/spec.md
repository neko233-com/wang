## ADDED Requirements

### Requirement: Release startup ownership of watched programs

CLI source and archive launchers and the native plugin host MUST transfer their initial checked program to the VM without retaining a launch-only strong reference while it runs.

#### Scenario: A source watcher outlives the first program
- **WHEN** the source watcher records its baseline and the VM replaces the initial application
- **THEN** the watcher retains input fingerprints and paths but does not keep the initial checked program alive
- **AND** real active calls and jobs may retain their own references until they finish

#### Scenario: An offered program is not committed
- **WHEN** a checked library without an application entry is offered to the running source VM
- **THEN** the currently installed program remains available and the rejected program has no startup owner
- **AND** a later compatible application can still commit

#### Scenario: An archive is installed
- **WHEN** a checked archive is handed to the CLI runner or native plugin host
- **THEN** startup transfers the program without cloning it for the watch loop
- **AND** the archive observer still watches the bytes originally read, not a second disk sample
