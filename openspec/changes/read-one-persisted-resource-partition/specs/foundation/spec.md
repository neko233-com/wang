## ADDED Requirements

### Requirement: Read a range from an explicit persisted resource partition index

The Win64 command MUST check exact lowercase pins and canonical u64 range
and verification-budget arguments before store access, then admit the
exact caller-pinned stored index. Within the same held root and catalog
it MUST resolve only the selected child through its pinned metadata and
verification budget. It MUST NOT use a writer, mutate the store, search
for an active index or fall back to another child.

#### Scenario: Existing selected child, absent sibling

- GIVEN a pinned top index, a valid range and the selected child available
- WHEN the sibling is absent
- THEN stdout contains exactly the requested bytes after verification

#### Scenario: Pin, range or budget refused

- GIVEN a wrong index pin or a refused range or verification budget
- WHEN the caller reads
- THEN no asset bytes are written to stdout and the store is unchanged
