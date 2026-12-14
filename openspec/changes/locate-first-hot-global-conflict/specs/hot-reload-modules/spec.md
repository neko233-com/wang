## ADDED Requirements

### Requirement: Locate the first rejected hot global in checked order

When retained globals cannot migrate, a VM hot swap MUST identify the first incompatible retained global in the candidate's checked initialization order. The existing capability, entry and marked-schema checks MUST retain precedence. The migration diagnostic MUST carry `E_HOT_SCHEMA_INCOMPATIBLE`, the candidate's source file and that global's declaration span. The safe-point rejection summary for this code SHALL append the available path, line and column, not a copy of the source line.

#### Scenario: Several modules declare incompatible globals with the same name
- **WHEN** a candidate's dependencies and their importer each have multiple incompatible retained globals
- **THEN** the first conflict follows the checked dependency and declaration order, not a hash traversal or lexical sort, and the diagnostic points into the candidate module rather than the old project.

#### Scenario: The host receives the rejection and retries
- **WHEN** a checked candidate is rejected through the embedding API
- **THEN** the existing callback receives the offending path and location through the usual diagnostic channels, no initializer runs, the old program and hot state keep serving, and a subsequent compatible update can commit.

#### Scenario: A schema declaration is already incompatible
- **WHEN** marked-schema preflight fails and retained values would also be incompatible
- **THEN** preflight remains the first error; no value migration or candidate initialization is attempted.
