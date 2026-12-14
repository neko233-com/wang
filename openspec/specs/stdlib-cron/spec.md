# stdlib-cron — Fixed-offset weekly schedules

## Purpose
Specify weekday admission and bounded step expansion for Wang's existing five-field cron package (PLAN E02). No timezone database, background timer or host primitive is required. See [the package guide](../../../docs/cron.md) for usage and [scoped verification](../../changes/expand-weekday-sunday-alias/verification.md) for Windows coverage.

## Requirements

### Requirement: CR1 — Explicit Sunday alias in weekday segments
The Wang cron parser MUST accept explicit weekday value 7 and normalize it to Sunday (0) alongside SUN. A list or range MUST select values in the raw, ascending domain 0..7 before normalization and de-duplication. Names keep their existing values SUN=0 through SAT=6. Wildcards (* and ?) and their steps MUST continue to expand over 0..6. The day-of-month and weekday match rule and fixed offsets MUST remain unchanged.

#### Scenario: One weekly event using mixed Sunday spellings
- **WHEN** a schedule for 00:15 UTC+08:00 uses weekday list 0,SUN,7 and the first local Sunday considered is 2024-01-07
- **THEN** next_matches from one millisecond before that event returns 1704557700000, 1705162500000 and 1705767300000 for the first three matches.

#### Scenario: Step before alias folding
- **WHEN** the weekday is 5-7/2
- **THEN** Friday and Sunday match, Saturday does not, and 7-1 and 5-8 remain invalid ranges.

#### Scenario: Wildcards and calendar rules
- **WHEN** the weekday is */2 or the day-of-month and weekday are jointly restricted to 1 and 7
- **THEN** the former selects Sunday, Tuesday, Thursday and Saturday; the latter selects the first day of the month or Sunday.

### Requirement: CR2 — Finite step expansion
Each cron field segment MUST advance only when its positive int64 step fits in the remaining span. An oversized positive step selects just the start; zero or negative steps, out-of-bounds endpoints and descending ranges MUST still fail. The alias MUST NOT expand any non-weekday domain.

#### Scenario: Positive int64 boundary
- **WHEN** weekday range 5-7 or minute range 1-59 has step 9223372036854775807
- **THEN** only Friday or minute 1 respectively is selected, without overflowing the increment.

#### Scenario: Reject invalid configuration
- **WHEN** the weekday is 8, 7-1, 5-8 or 5-7/0
- **THEN** parsing fails before a schedule is published.
