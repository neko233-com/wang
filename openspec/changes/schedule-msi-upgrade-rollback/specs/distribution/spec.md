## ADDED Requirements

### Requirement: Transactional MSI major upgrade removal

Windows MSI authoring MUST schedule existing-product removal after transaction initialization.

#### Scenario: Preserve the replacement policy

- **WHEN** the Windows MSI source declares replacement of an existing Wang product
- **THEN** it sets the WiX major-upgrade schedule to `afterInstallInitialize`
- **AND** the existing downgrade policy, installation scope, identifiers, payloads, embedded cabinet and PATH behavior remain unchanged

#### Scenario: Verify a recoverable guest rollback

- **WHEN** real rollback is verified for Windows release acceptance
- **THEN** an isolated Windows guest test confirms that a recoverable replacement failure after existing-product removal restores the old product registration, payload and machine PATH entry
- **AND** a source-only or package-table check does not count as observed installation or rollback
