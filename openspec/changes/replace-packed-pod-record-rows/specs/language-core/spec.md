## ADDED Requirements

### Requirement: Keep packed local mutation narrow

Only direct simple assignment of a same-nominal whole record to an indexed `var` packed local SHALL be accepted. The checker SHALL NOT accept writes through `let`, compound row assignment, field-of-row writes, passing or erasing the whole place, counted capacities beyond eight, or annotation/async/scoped failure promises not supported by the checked packed layout.

#### Scenario: Refuse aggregate escape or indirect mutation

- **WHEN** a program writes a field of `rows[signedIndex]`, tries to replace a row of `let rows`, or uses the complete `var rows` as an argument
- **THEN** the checker reports a source diagnostic before source, archive or native execution.
