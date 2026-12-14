## ADDED Requirements

### Requirement: Shared active import depth bound

Filesystem and archive loading MUST enforce a common cap of 64 active
modules including the entry. Already loaded modules and completed siblings
MUST NOT consume another active slot. Reject a too-deep source project before
native code generation or archive publication.

#### Scenario: A chain at and beyond the bound
- **GIVEN** a linear import chain of 64 active modules
- **WHEN** it is loaded from source and packed, then reopened
- **THEN** both source and archive succeed, while adding an extra active module fails cleanly
