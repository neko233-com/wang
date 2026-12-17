## ADDED Requirements

### Requirement: Opt-in multi-file checked rename patch handoff

With `--multi-file`, rename-patch MUST produce one bounded read-only unified
diff for the existing checked local rename and exact expected snapshot. It
MUST sort changed files by exact portable package-relative path, preserve
original UTF-8 and line endings, and share a 256 KiB total patch limit. The
default single-file contract MUST remain unchanged.

#### Scenario: Export both exact checked files

- **WHEN** the pinned rename edits an admitted declaration and a direct call in different files
- **THEN** the option emits one diff in path order without changing any source
- **AND** unrelated same-named bindings do not acquire edits

#### Scenario: Refuse the entire patch

- **WHEN** a later file cannot be rendered, the total patch budget is exceeded, or the source snapshot is stale
- **THEN** no patch bytes are written to stdout and the command returns a bounded diagnostic
