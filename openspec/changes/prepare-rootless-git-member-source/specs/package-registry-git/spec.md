## ADDED Requirements

### Requirement: Explicitly install an exact Git member source from an empty cache

The package manager MUST accept an explicit request selecting one direct named
Git member source and an expected full commit. It MUST verify the fetched
branch or tag identity, the selected commit and the installed member graph
before publishing a new application lock. It SHALL NOT require a synthetic
repository-root Wang package, advance an existing pin, or replace an existing
checkout to satisfy an install. A supported installer MUST expose a
complete checkout generation with a no-replace same-volume operation and
refuse a changed application manifest before replacing its lock.

#### Scenario: Install separate packages in a rootless repository

- **WHEN** an explicit install supplies the exact commit currently named by its branch or tag and all required member manifests and entries are valid
- **THEN** the packages can be checked and run offline against the selected same-repository snapshot without a repository-root Wang manifest

#### Scenario: Refuse a wrong pin or an invalid member

- **WHEN** the named source peels to a different commit or its member graph cannot be admitted
- **THEN** the previous application lock and installed generations remain unchanged
