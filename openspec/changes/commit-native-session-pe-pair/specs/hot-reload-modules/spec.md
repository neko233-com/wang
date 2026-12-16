## ADDED Requirements

### Requirement: Native build sessions commit through the executable

A supported Windows native build session SHALL reserve the exact report before publishing a replacement executable. It SHALL keep the original report recoverable until the executable rename commits. It SHALL NOT overwrite or delete the published pair after an indeterminate outcome.

#### Scenario: An incumbent path cannot be replaced
- **WHEN** a valid staged replacement cannot reserve the original report
- **THEN** the executable and report remain unchanged
- **AND** if PE replacement is instead demonstrably refused before commit, the exact held report is restored

#### Scenario: A valid replacement commits
- **WHEN** a replacement commits through the executable rename
- **THEN** the session returns the executable and report identities only after verifying both files
- **AND** an uncertain result does not authorize destructive repair
