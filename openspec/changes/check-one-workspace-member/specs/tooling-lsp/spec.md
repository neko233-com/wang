## ADDED Requirements

### Requirement: Check one explicit local workspace member

The CLI SHALL accept `wang check ROOT --workspace-member ID` only for one exact declared member of a bounded local workspace. It SHALL admit the configured local path graph, then use the ordinary checker on the selected entry and its actual imports. It SHALL NOT read unrelated source, run hooks or Git, or access locks or build artifacts. This mode SHALL conflict with `--all` and `--session`.

#### Scenario: Two products share a package

- **WHEN** explicit products share a declared local dependency and request their own profiles
- **THEN** each check applies the selected product profile and reads only its actual source closure
- **AND** an unrelated malformed source is not read, but the declared manifest graph must still be valid

#### Scenario: Reject unknown or unowned source

- **WHEN** the member ID is undeclared or mis-cased, or checked source would cross its declared physical owner
- **THEN** the command refuses without auto-discovery, lock resolution, acquisition, or writes
- **AND** its diagnostic uses the requested ordinary text, JSON document, or JSONL output

#### Scenario: Reject ambiguous local imports before acquisition

- **WHEN** a source import uses a parent component, or the selected declared graph names a local dependency with an existing built-in key
- **THEN** reject the invalid import before path joining, or the collision before opening source, with no fallback to the built-in implementation.
