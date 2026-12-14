## ADDED Requirements

### Requirement: Native logging for engine diagnostics

The Windows native backend SHALL dispatch supported console logging to the runtime using the configured clock, format and severity. Unsupported message forms MUST report an error.

#### Scenario: Fixed-clock console diagnostics

- **WHEN** the engine uses a fixed clock and console appender to print formatted info and warning messages
- **THEN** interpreter and native output bytes match

#### Scenario: Windows native renders structured pattern fields

- **WHEN** the standard logging sample uses Info, InfoFields and Warn
- **THEN** the Windows Cranelift native program MUST route info to stdout, warnings to stderr and render compact key=value fields in pattern records, matching the interpreter after timestamp removal
