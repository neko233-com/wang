## ADDED Requirements

### Requirement: Reproduce ordinary Wang archive bytes without lifecycle or installation

The CLI SHALL accept `verify-lib ARCHIVE --source PROJECT` and compare the entire candidate file against fresh ordinary library bytes from the requested source and target, without decoding, loading or running the candidate. The query MUST NOT run project hooks, fetch or change a Git checkout, write a lock or publish a package or report file.

#### Scenario: Relocated local graph

- **WHEN** a project with relative files, a path package and embedded modules is reproduced from equivalent sources in another directory
- **THEN** identical archive bytes MUST yield exit 0 and status `match`
- **AND** JSON MUST report both lengths and SHA-256 values plus the reference module digests in archive-name order

#### Scenario: Complete comparison detects a change

- **WHEN** a local input, effective policy or wire byte changes the product, including a strict prefix
- **THEN** the comparison MUST exit 1 with status `different` and the zero-based first differing byte, including EOF
- **AND** the stored candidate and any existing pack report MUST remain untouched

#### Scenario: The reference or candidate is unavailable

- **WHEN** a selected external edge is not a pure path dependency, a lock or source fails validation, or the candidate is unreadable
- **THEN** the query MUST exit 2 with status `unverified`, a reason and no comparison evidence
- **AND** unsupported dependency resolution MUST stop before any Git lookup, fallback build or lifecycle dispatch
