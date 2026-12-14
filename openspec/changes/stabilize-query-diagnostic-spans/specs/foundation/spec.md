## ADDED Requirements

### Requirement: Stable positioned diagnostics in single-document queries
Versioned query diagnostics MUST include a nullable `span` with zero-based, end-exclusive UTF-8 byte offsets when source and range are known. They MUST sort by displayed path and byte range with deterministic ties. Missing paths and ranges sort first. Existing fields, protocol identifiers, exit status and legacy diagnostic JSON Lines MUST remain compatible.

#### Scenario: Diagnostics across sources with Unicode
- **WHEN** a failing read-only query sees errors across files, including an error after non-ASCII source characters
- **THEN** its single JSON document lists errors in path and position order, and the reported byte range slices the original source.

#### Scenario: The failure has no source span
- **WHEN** an input or layout error has no source location
- **THEN** the query diagnostic carries `span: null` and retains the previous status and version.

#### Scenario: Legacy stderr records
- **WHEN** the caller requests `--error-format json`
- **THEN** the existing stderr records remain unchanged and do not acquire the query-only property.
