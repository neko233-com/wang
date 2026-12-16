## ADDED Requirements

### Requirement: Bounded byte-window order report consumer

The existing Wang order report example SHALL offer an explicit
`--bounded-csv` input mode on the Win64 bounded-file capability. It MUST cap
untrusted input at 1,048,576 bytes before parsing and pass at most 4,096
bytes per window through the incremental UTF-8/CSV input path. It MUST NOT
reassemble an entire decoded string or retain all parsed CSV rows. The same
currency, duplicate-ID, status-filter and exact decimal ledger rules MUST
apply, and no output may be returned or published before finish succeeds.
The option MUST NOT change existing text CSV or YAML input modes.

#### Scenario: Split input produces the existing exact ledger
- **WHEN** windows split a UTF-8 scalar, quoted field, CRLF and large decimal quantity
- **THEN** the report is the same as the existing textual CSV input under the same currency and filter

#### Scenario: Later bad input invalidates the whole report
- **WHEN** a complete row is followed by invalid UTF-8 or an unterminated quoted field
- **THEN** report the byte or logical CSV position and refuse without publishing a partial report
