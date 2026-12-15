## ADDED Requirements

### Requirement: Report the stage of an unverified local archive comparison

The existing `wang-verify-lib/1` JSON response MUST distinguish a failed reference check from a candidate read failure without requiring clients to parse the legacy error string.

#### Scenario: The trusted reference does not pass validation

- **WHEN** the local reference's dependency, lock, source or policy validation returns diagnostics
- **THEN** the JSON document reports `unverified` with exit 2, no comparison evidence, and stage `reference_validation`
- **AND** `diagnostics` keeps the existing query order, codes, notes and available source positions including exclusive-end UTF-8 byte spans

#### Scenario: A different stage does not have compiler diagnoses

- **WHEN** the selected options, reference setup, reference encoding or candidate read fails without compiler diagnostics
- **THEN** the JSON reports the corresponding stable stage `options`, `reference_setup`, `reference_encoding` or `candidate_read`
- **AND** the diagnostics array is empty; the legacy error string is unchanged and candidate source locations are not invented

The added fields appear only on JSON exit 2. Exit 0/1 reports and default human output are unchanged. Comparing remains a local read-only operation; it does not decode or run the candidate, invoke hooks, fetch or repair packages, or write locks, archives, or reports.
