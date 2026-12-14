## ADDED Requirements

### Requirement: Pack source count describes the checked module graph

Every `wang-pack/1` writer MUST report the number of distinct checked Wang source modules in `source_files`, using the same graph as `entry_module` before any native trimming. Embedded sources count once by module identity. Manifests and locks MUST NOT contribute to that count.

#### Scenario: Configuration without source graph changes

- **WHEN** a single-module package is built with and without a valid empty dependency lock
- **THEN** the count is one in both reports, with identical pack report and library bytes for otherwise identical inputs.

#### Scenario: Embedded dependency loaded through multiple imports

- **WHEN** an entry imports decimal and its embedded dependency bigint, also reached transitively
- **THEN** the report counts the three checked modules exactly once and the entry ID still selects the reported archive entry.

#### Scenario: Invalid lock

- **WHEN** the input lock is invalid
- **THEN** compilation still rejects the input before publishing a fresh archive or report.
