## ADDED Requirements

### Requirement: Explicit hosted Win64 native link inputs

The Windows x64 hosted diagnostic route MUST link the synchronization object and Winsock import library using the selected MSVC and SDK. Its generated synchronization object MUST be reused when source and target are unchanged. Default self-linked native builds MUST NOT require this route or switch to it after failure.

#### Scenario: Cold and warm explicit link
- **GIVEN** the supported MSVC/SDK and an explicitly hosted Windows x64 build
- **WHEN** hello is built first into an empty destination and then into that same directory
- **THEN** both artifacts exit successfully with the VM output and the warm build reuses the sync object
