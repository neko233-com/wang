## ADDED Requirements

### Requirement: DT5 — Parse a single fractional digit as tenths of a second

In `datetime.parse` and `datetime.parse_at`, an unquoted single `S` MUST consume exactly one ASCII decimal digit and contribute that digit times 100 milliseconds. A missing or non-digit character there MUST panic. The following input MUST remain available to the next token. For supported whole timestamps, formatting and parsing at the same fixed offset with `S`, `SS` or `SSS` MUST yield the start of the containing 100, 10 or 1 ms interval, respectively.

#### Scenario: A literal digit follows the fraction

- **WHEN** a caller parses `05:30:00.97` with pattern `HH:mm:ss.S'7'` and default offset +330 minutes
- **THEN** the result is 900 milliseconds after the epoch; the literal consumes the final 7.

#### Scenario: Precision before the Unix epoch

- **WHEN** a caller formats and parses the instant -1 ms using the full UTC date and clock through seconds followed by `.S`, `.SS` or `.SSS`
- **THEN** the respective instants are -100, -10 and -1 milliseconds, never the next second.

#### Scenario: Nothing supplies a tenth

- **WHEN** the cursor at a single `S` is at the end of the text or points to a letter
- **THEN** the parser panics rather than returning a zero fraction.
