## ADDED Requirements

### Requirement: Compact YAML sequence items recognize both ASCII separators

The two yamlconfig entry points MUST recognize a block sequence dash followed by ASCII space or horizontal tab in item position. Compact items use the existing Unicode-scalar column rule, not visual tab stops. Other Unicode whitespace remains content. Tab indentation, the document-marker policy, and raw input budgets are unchanged.

#### Scenario: The same ledger uses either delimiter
- **GIVEN** two ordinary order documents differing only in ASCII space versus horizontal tab just after each sequence dash.
- **WHEN** yamlconfig parses them and the existing order ledger summarizes their rows.
- **THEN** both reports retain the same ordered IDs, quantities and exact decimal totals.

#### Scenario: Nested values and raw budget boundaries
- **GIVEN** a nested sequence, mixed ASCII layout after dashes, a quoted hash, an empty item and a nonbreaking space following a plain dash.
- **WHEN** the caller uses the documented entries and retries the number-text input after a budget failure.
- **THEN** the nested scalar and null survive; the nonbreaking space is content; the original document and line budgets still apply before parsing.
