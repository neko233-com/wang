## ADDED Requirements

### Requirement: Exact-width narrow signed register execution

Eligible synchronous Wang scalar helpers SHALL use the verified private register path for same-width int8, int16 and int32 binary arithmetic and comparisons. The operations SHALL preserve canonical signed words, signed ordering, exact wrap, existing arithmetic traps and the checked source span.

#### Scenario: Narrow signed machine boundary

- **WHEN** checked code adds, subtracts, multiplies, divides, takes a remainder, or compares two operands of the same narrow signed width
- **THEN** source, rechecked archive and native execution agree on width wrap, negative comparisons and the signed minimum divided/taken modulo minus one.
- **AND** chained remainder keeps the parsed association and the sign of its dividend.

#### Scenario: Traps and unproved values

- **WHEN** a checked signed operation divides by zero after a preceding effect
- **THEN** that effect occurs once, the existing trap names the checked operation, and later operands do not run.
- **AND WHEN** a private call or return uses a wrong tag or noncanonical word, or lowering cannot prove equal widths
- **THEN** execution does not treat that word as a valid narrow register operand.
