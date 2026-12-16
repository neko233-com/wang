## ADDED Requirements

### Requirement: Explicit application profiles are fail-closed before filesystem loading

The shared checked filesystem loader SHALL validate any explicitly requested profile against the active application-root manifest. It SHALL refuse an undeclared profile before consulting locks, source files, dependency resolution, or the parse cache. Omitting the profile SHALL retain the base policy, and dependencies without that named profile SHALL retain their existing inheritance rules.

#### Scenario: Unknown profile with malformed or missing inputs

- **WHEN** a checked filesystem build explicitly requests a profile absent from the root manifest, while a lock or source input is invalid or missing
- **THEN** it SHALL reject the profile first without preparing an executable candidate

#### Scenario: A watched profile was renamed

- **WHEN** a direct-project source watcher receives the updated root project after its selected profile has been renamed
- **THEN** it SHALL reject the missing selection without reusing a cached checked graph or falling back to the root base grant

#### Scenario: Declared profile uses a local dependency without the profile name

- **WHEN** the root declares the requested profile and a resolved local dependency has only its base policy
- **THEN** the dependency SHALL retain existing base-policy inheritance under the root's checked permission boundary
