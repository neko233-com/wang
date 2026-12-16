## ADDED Requirements

### Requirement: Checked VM commits the observed archive identity with the installed generation

The checked VM SHALL install the digest of the exact decoded archive bytes in the same successful load transaction as its checked program, globals, and runtime policy, before post-commit host output or a success notice. A successful load without an observed archive SHALL carry no archive identity.

#### Scenario: A checked candidate fails during initialization

- **WHEN** a replacement archive is observed and its initialization fails before commit
- **THEN** the previously installed archive identity, program, hot values, and policy SHALL remain installed

#### Scenario: A host callback interrupts after archive commit

- **WHEN** buffered output from a successfully installed archive reaches a host callback that unwinds
- **THEN** the already committed archive SHALL retain its identity
- **AND** reoffering those exact bytes to the VM reload boundary SHALL NOT initialize or restart that generation again
