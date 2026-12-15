# stdlib-datetime — Fixed-offset calendar input

## Purpose

Specify the fixed-offset ISO subset and text tokens in pattern input consumed by Wang's built-in datetime package (PLAN E02). See [the library guide](../../../docs/datetime.md) and [focused Windows verification](../../changes/validate-iso-calendar-fields/verification.md).

## Requirements

### Requirement: DT1 — Complete fixed-offset calendar input

After trimming outer whitespace, `datetime.parse_iso` MUST accept ASCII `yyyy-MM-dd` at UTC midnight or that date followed by T or one ASCII space and `HH:mm:ss`. The date MUST exist in the proleptic Gregorian calendar (0000–9999). Clock hours MUST be 00–23, minutes and seconds 00–59. Invalid fields MUST panic before conversion, not roll over.

#### Scenario: Century and leap-year boundaries

- **WHEN** a caller parses 2000-02-29, 1900-02-29 or 2024-04-31
- **THEN** only the first date yields midnight UTC; neither invalid date becomes the first day of the next month.

#### Scenario: No implicit clock rollover

- **WHEN** the time is 24:00:00, 25:15:00, 23:60:00 or 23:59:60
- **THEN** the parser rejects the timestamp rather than returning another time on the same day.

### Requirement: DT2 — Fractional seconds and numeric offsets

Only the clock form MAY include a fraction or zone. A point MUST have one or more ASCII digits, padded or truncated to milliseconds without rounding. The suffix MUST be empty (UTC), uppercase Z or a sign and HH, HHMM or HH:MM in ASCII, with hours 00–23 and minutes 00–59. Malformed fields and trailing characters MUST panic.

#### Scenario: Preserve subsecond and offset semantics

- **WHEN** a caller parses 1970-01-01T05:30:00.98765+0530
- **THEN** the result is 987 milliseconds after epoch with offset 330 minutes.

#### Scenario: Validate beyond the retained digits

- **WHEN** a timestamp ends in .125notes, .Z, +08:, +08:60, +24 or Zextra
- **THEN** no DateTime is returned, even if the preceding clock and first three fractional digits are valid.

### Requirement: DT3 — Consume month and weekday tokens by their actual width

`datetime.parse` and `datetime.parse_at` MUST match the formatter's case-sensitive English names for `MMM`, `MMMM`, `EEE` and `EEEE`. The text cursor MUST consume the matched name, not the width of the pattern token. `E` MUST consume one ASCII digit from 1 (Monday) to 7 (Sunday). An unknown name or weekday MUST panic. Weekdays are labels: they MUST NOT change the date or be checked against it.

#### Scenario: Full and abbreviated names next to other fields

- **WHEN** parsing `2024年September 01 Sunday` as `yyyy'年'MMMM dd EEEE` or `Sun, 01 Sep 2024` as `EEE, dd MMM yyyy`
- **THEN** both produce 2024-09-01 at midnight in the requested offset, without losing the next field or defaulting to January.

#### Scenario: Weekday names and digits are labels

- **WHEN** the pattern begins with `E ` or `EEEE ` followed by `yyyy-MM-dd` and the text is `1 2024-09-01` or `Monday 2024-09-01`
- **THEN** both retain September 1 even though that date was a Sunday.

#### Scenario: Reject unrecognized names and weekday numbers

- **WHEN** a caller supplies `Sept` for `MMMM`, `sep` for `MMM`, `Sund` for `EEEE`, `Xxx` for `EEE`, or `0` or `8` for `E`
- **THEN** parsing panics rather than substituting a date or ignoring the text.

### Requirement: DT4 — Match literal scalars and consume the full pattern input

Both pattern parsers MUST consume quoted and unquoted literals exactly by Unicode scalar value, including combining marks and NUL. A missing closing quote, different or incomplete literal or unconsumed input MUST panic. Inputs retain the existing outer `Trim()` unless the pattern specifies literal whitespace at either edge, in which case both edges MUST match without trimming. Matching MUST NOT fold case or normalize Unicode.

#### Scenario: Quoted and unquoted text preserve scalar boundaries

- **WHEN** an emoji, decomposed accent and NUL occur between a full month and day, with a literal 年 after the year
- **THEN** the parser accepts the matching formatter output and reads the day at the right scalar position.

#### Scenario: Reject a literal mismatch and trailing data

- **WHEN** a different scalar replaces a literal, a quoted literal is incomplete, or the input has an extra NUL after the last token
- **THEN** parsing panics instead of returning the parsed prefix.

#### Scenario: Explicit spaces are part of the format

- **WHEN** a quoted space terminates the pattern
- **THEN** the text needs that exact space; without explicit edge whitespace, outer Unicode whitespace remains optional.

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
