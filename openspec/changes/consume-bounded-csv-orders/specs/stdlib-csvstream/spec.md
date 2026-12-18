## ADDED Requirements

### Requirement: Bounded byte-window order report consumer

The Wang order report SHALL offer a separate explicit Win64 entry which caps input at 1,048,576 bytes on the existing bounded file capability.
It MUST feed at most 4,096 bytes per window through incremental UTF-8/CSV parsing, and MUST NOT reassemble a whole decoded string or retain all parsed rows.

#### Scenario: Split input produces the same ledger
- **WHEN** windows split a UTF-8 scalar, quoted field, CRLF and large decimal quantity
- **THEN** the bounded entry produces the same report as ordinary CSV under the same currency and filter

#### Scenario: Later bad input invalidates the whole report
- **WHEN** a complete record is followed by invalid UTF-8 or an unclosed quote
- **THEN** report the byte or CSV position without publishing a partial report

#### Scenario: Ordinary project compiles independently
- **WHEN** the ordinary package entry is checked or built without importing the Win64 entry
- **THEN** no native call to the bounded-file capability is present in the ordinary closure

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** It MUST share the currency, duplicate-ID, status-filter and exact decimal ledger rules, and MUST NOT publish a report before successful finish.
- **AND** The portable package entry MUST NOT depend on the Win64 entry, the bounded CSV parser or a call to the Win64-only filesystem capability.
- **AND** Existing `--csv` and YAML behavior MUST stay unchanged.
- **AND** Both entries MUST use the same report rendering and the same help, output, status and formatting rules where applicable.
