# stdlib-datetime — Fixed-offset calendar input

## Purpose

Specify the ISO input subset consumed by Wang's built-in datetime package (PLAN E02). See [the library guide](../../../docs/datetime.md) and [focused Windows verification](../../changes/validate-iso-calendar-fields/verification.md).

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
