## ADDED Requirements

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
