## ADDED Requirements

### Requirement: Compare checked test discovery in Wang without execution

The Wang test-plan application SHALL consume successful `wang-tests/1` inventories without loading the test projects, running test code or launching a child. It MUST validate the available evidence before emitting a `wang-test-plan/1` report. Its decision MUST describe discovery only, not test success, backend support or permission to execute.

#### Scenario: Changed identities at equal counts

- **WHEN** two inventories on the same declared host have equal totals but previously runnable tests are absent, skipped, platform-limited or excluded
- **THEN** comparison MUST exit 3 and report the lost and gained runnable identities by sorted literal file and function with the opposite side's reason
- **AND** graph-local module renumbering alone MUST NOT count as loss

#### Scenario: Single inventory and genuinely empty selection

- **WHEN** no baseline is supplied
- **THEN** the report SHALL omit comparison fields and allow an inventory with runnable cases
- **AND** allowing empty SHALL apply only to no selected or excluded rows, never loss, skipped-only or excluded-only evidence

#### Scenario: No reliable comparison

- **WHEN** an input has a missing or different host, contradictory selection tags or totals, duplicate file/function identities, failed checks, unsupported format or diagnostics
- **THEN** the application MUST fail without publishing a partial difference or labeling the other side's cases missing
