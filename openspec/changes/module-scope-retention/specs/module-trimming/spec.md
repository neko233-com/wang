## ADDED Requirements

### Requirement: Module acceptance boundary
The compiler MUST treat a source module or built-in capability domain as the public trimming unit. The default native report SHALL identify each loaded module as included or excluded and show direct dependencies. A retained module MAY retain unused members. No gate shall depend on a precise count, spelling, or traversal path of individual functions.

#### Scenario: Enabled and excluded module
- **WHEN** the same app is built with and without an optional module
- **THEN** compare the module decision, unique module data or initialization effect, relevant runtime domains, actual output and artifact size; no per-function symbol audit is required

#### Scenario: Required dependency
- **WHEN** a reachable call, global, enum constant or reflection query requires an explicitly removed module
- **THEN** fail the build with a module diagnostic rather than silently restoring it or falling back to a VM bundle

#### Scenario: Optional diagnostic detail
- **WHEN** WANG_RETENTION_DETAILS is not exactly 1
- **THEN** omit the per-function and per-global tables and symbol inventories from the normal report; opting in to details must not change emitted code or trimming policy
