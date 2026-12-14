## ADDED Requirements

### Requirement: Offline path graph lock validation and no-write behavior

`wang get` and `wang get --update` MUST validate existing lock files for discovered path packages, including leaves. A graph with only effective path dependencies MUST NOT create, replace or delete the root lock file. A missing path-package lock remains valid. The mixed Git/path lock format and Git pin selection are unchanged.

#### Scenario: Unsupported lock in a local leaf

- **WHEN** an app uses a local library whose `wang.lock` version is unsupported
- **THEN** both get forms fail as the ordinary checker does, without changing either lock.

#### Scenario: No Git dependency to pin

- **WHEN** the app resolves only local paths, including a path override of Git metadata
- **THEN** both get forms resolve successfully if the selected inputs are valid, preserving an existing root lock byte-for-byte or leaving it absent.
