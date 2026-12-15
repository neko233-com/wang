## ADDED Requirements

### Requirement: Workspace check legacy JSONL

An explicit `wang check --all --error-format json` MUST emit only the existing nine-field diagnostic records on stderr. It MUST preserve check order, progress and totals on stdout, diagnostic coordinates, and exit 1 on failure. This mode MUST NOT execute the project.

#### Scenario: Different member failures and continued checking

- **WHEN** one member has a located checker error, another has an unlocated setup error, and a later member is valid
- **THEN** both errors MUST preserve their location or null fields and append the member name and path as a note, and the later member MUST still be checked
- **AND** stderr MUST NOT contain member prose, a plain failure footer, or versioned query fields

#### Scenario: Workspace discovery fails before the first member

- **WHEN** the workspace cannot be discovered
- **THEN** the same renderer MUST report the discovery error as one unlocated record with no member note
- **AND** the default text and versioned query modes MUST remain unchanged
