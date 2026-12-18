## ADDED Requirements

### Requirement: Explicit pinned resource partition directory

The partition index MUST accept one caller-pinned exact namespace and digest, bounded canonical rows with unique stable IDs and ordered disjoint inclusive intervals, and an exact child V2 receipt and catalog root pin per row.
Admission MUST reject malformed rows and trailing bytes.

#### Scenario: One later partition

- GIVEN two independently bounded children with more total groups than either supports alone
- WHEN the caller requests an asset from the later interval
- THEN the reader opens only that child and uses its existing bounded payload verifier

#### Scenario: Missing or conflicting authority

- GIVEN a gap, missing selected child, mismatched root or child extending outside its interval
- WHEN a read is attempted
- THEN it returns no asset bytes and must not probe any sibling or change the store

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** A selected child MUST match the pinned root and its existing ordered asset bounds MUST lie within the reserved interval before the reader opens payload.
- **AND** No index lookup may fall back to a sibling, implicit current snapshot or scan.
