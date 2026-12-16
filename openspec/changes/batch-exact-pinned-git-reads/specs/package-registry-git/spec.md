## ADDED Requirements

### Requirement: Batch pinned package queries without widening authority

An ordinary pinned package loader MAY batch a bounded number of exact member lookups or reuse an exact original Git blob within a single load. It SHALL preserve the selected checkout, commit, literal path and regular tree mode, and SHALL independently compare each consumed working input against its canonical blob.

#### Scenario: Checked sibling files share a canonical Git blob
- **WHEN** one selected package imports several authored sibling files with identical pinned content
- **THEN** each path still has its own exact tree identity and working input check
- **AND** the loader can reuse the original Git blob only within that load
- **AND** a changed working sibling or a nonregular tree member still refuses publication
