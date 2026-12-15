## ADDED Requirements

### Requirement: CR3 — Strict successors across the signed epoch
Cron MUST match the local minute containing an int64 Unix millisecond, including negative instants, with the schedule's int32 minute offset. A successor MUST be the first matching representable minute start strictly after the input. Search MUST end at the earlier of the last representable start and 5 × 366 days after the first candidate, inclusive. A missed search MUST keep the no-match panic, not wrap, repeat or saturate.

#### Scenario: Negative partial minute and exact boundary
- **WHEN** an every-minute schedule starts at -60001, -60000 or -1 ms
- **THEN** the respective next starts are -60000, 0 and 0 ms.

#### Scenario: A local instant can exceed the UTC millisecond range
- **WHEN** the input is INT64_MAX at offset +480 or INT64_MIN at offset -480
- **THEN** the local minute is Sunday in August at 15:12 or Sunday in May at 08:47 respectively, not the result of wrapping local milliseconds.

#### Scenario: A bounded successor exists near the end
- **WHEN** the input is 9223372036854719999 ms and every minute matches
- **THEN** the result is 9223372036854720000 ms, even though a full additional search horizon would exceed INT64_MAX.

#### Scenario: No representable successor
- **WHEN** the input is at or after 9223372036854720000 ms
- **THEN** there is no strictly later representable minute start and the existing no-match panic applies.
