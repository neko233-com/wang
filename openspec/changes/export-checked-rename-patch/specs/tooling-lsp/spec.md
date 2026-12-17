## ADDED Requirements

### Requirement: Read-only checked CLI rename patch handoff

The rename-patch command MUST require the preview's snapshot digest and
rebuild a checked semantic rename against the exact current source graph.
It MUST return only a bounded unified text diff for a single changed file.
It MUST NOT apply the patch, accept externally authored edits, or run Git
or project code.

#### Scenario: Exact checked rename produces a byte-preserving diff

- **WHEN** the current snapshot matches the expected digest and the semantic rename changes one admitted file with an unquoted portable path and complete LF or CRLF lines
- **THEN** the command emits a deterministic localized unified diff
- **AND** the diff keeps the exact UTF-8 text and original terminators on its source and context lines

#### Scenario: No patch is returned for stale or unsupported input

- **WHEN** the checked inputs have changed or the edit is unsupported, spans multiple files, or exceeds the patch budget
- **THEN** the command exits with a bounded diagnostic and no patch on stdout
- **AND** the workspace is unchanged
