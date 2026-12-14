## ADDED Requirements

### Requirement: Native Windows test file process ownership

The Windows x64 CLI MUST launch every selected native test executable in a separate
Job at creation and reject unowned execution. It MUST capture stdout and stderr
without waiting for exit first, verify root termination, Job quiescence and both
streams before counting any results, and terminate only the affected tree on error.
Infrastructure failures MUST fail the command without inventing case results.

#### Scenario: Legitimate native file and long output
- **WHEN** a file writes more than a pipe buffer to each stream and runs a finite child
- **THEN** without an explicit limit its execution has no wall-clock budget and its complete ordered results, diagnostics and exit status are checked normally.

#### Scenario: Optional execution budget expires
- **WHEN** a Windows x64 native image exceeds a positive `--native-timeout-ms` measured from its start, excluding file queueing and compilation
- **THEN** the CLI MUST stop that tree, retain any original diagnostics before reporting the incident, fail the file without counting partial rows and allow independent selected files to finish.

#### Scenario: Invalid limit
- **WHEN** the limit is zero, malformed, or requested outside supported native execution, including discovery-only commands
- **THEN** the CLI MUST reject it before execution.

#### Scenario: Root exit is insufficient
- **WHEN** the root exits with a live descendant, incomplete capture, a mismatched status or inconsistent result rows
- **THEN** the CLI MUST report a file error, use bounded cleanup and never silently count that file as passed.
