## ADDED Requirements

### Requirement: Weighted progress and Windows test evidence are separate

A local Wang report MUST calculate the five weighted scope percentages from explicit operator estimates. A supplied Windows Stable receipt MUST be listed separately and does not raise any estimate. The CLI neither authenticates receipt contents nor runs tests.

#### Scenario: Generate an estimate with a matching Windows receipt
- **WHEN** five integer scores and formal contract counts are supplied for one full Git commit
- **THEN** report the weighted total, Windows-core and other-platform percentages
- **AND** when a matching wang-local-ci/1 receipt is supplied, include its matched VM/native count only under the receipt field

#### Scenario: Refuse inconsistent claims
- **WHEN** an estimate starts formal cross-platform progress before both Windows core scores reach 100, or provides a mismatched or unmatched receipt
- **THEN** the tool MUST fail without emitting a progress result
