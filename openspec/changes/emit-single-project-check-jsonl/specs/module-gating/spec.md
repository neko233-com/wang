## ADDED Requirements

### Requirement: Single-project check failure is JSONL on stderr

For `wang check --error-format json` on one project, any diagnosed failure after command-line parsing MUST produce only complete legacy diagnostic objects, one per stderr line, and exit nonzero. Project discovery and profile-selection failures MUST use null location fields. The existing record fields, check-generated row order and source coordinates MUST be preserved.

#### Scenario: Multiple source diagnostics in a single project

- **WHEN** a project has normal syntax or type errors in source or imports and is checked using this format
- **THEN** parsing every stderr line as one object succeeds; no plain failure footer or versioned envelope is appended.

#### Scenario: Error before checking a source file

- **WHEN** an ordinary project path is missing or the requested module profile is undeclared
- **THEN** one JSON diagnosis with null location is written to stderr and the command fails. Text checks, `--all` reporting and `check --json` keep their existing contracts.
