## ADDED Requirements

### Requirement: The retention reader validates package edges against direct imports

A Wang retention module report MUST accept a package edge only as a two-element array containing a nonempty name and integer target ID listed in the same row's validated direct imports. Preserve existing module/import diagnostics, input ordering, repeated valid tuples and legacy function-only reports. This validates graph consistency, not executable identity, authorization or runtime linkage.

#### Scenario: Package labels do not invent graph edges
- **GIVEN** a manifest includes ordinary file imports and a package imported through two aliases.
- **WHEN** the reader reports the checked graph.
- **THEN** the repeated valid package pairs remain in their original order. A missing or indirect package target returns a diagnostic rather than a successful report.
