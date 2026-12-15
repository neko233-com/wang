## ADDED Requirements

### Requirement: Explicit offline Windows release input

The PowerShell installer MUST use only the explicitly selected local release inputs in offline mode.

#### Scenario: Select the exact local version and native package

- **WHEN** an operator specifies `-OfflineReleaseRoot` and an exact numeric `-Version X.Y.Z` for supported native Windows x64 or ARM64
- **THEN** the installer selects only `vX.Y.Z/SHA256SUMS` and the fixed matching Windows MSI from the local fixed disk directory
- **AND** it neither reads GitHub credentials nor calls a release API, mirror, download or fallback
- **AND** missing, linked, out-of-scope or conflicting inputs stop without activating any version

#### Scenario: Validate and stage before activation

- **WHEN** a new offline version is supplied
- **THEN** the installer reads the entire bounded checksum table, requires an exact selected asset digest, and checks the copied MSI bytes before extraction
- **AND** publication requires the two expected extracted files and never overwrites an existing version directory
- **AND** validation or extraction failure leaves the active selection and PATH unchanged
- **AND** an already installed version remains separately selectable by explicit `-Use` without fetching a release

A local checksum table is not proof of origin. This requirement does not provide a Windows-wide transaction if the OS rejects a later junction or PATH operation.
