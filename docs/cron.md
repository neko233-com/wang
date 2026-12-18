# Built-in cron

`cron` is part of the Wang standard library, not an external package. No
`wang.toml` dependency is required.

```wang
import cron;
import datetime;

fn main() {
    let schedule = cron.parse("*/15 9-18 * * MON-FRI");
    let next = schedule.next_after(datetime.now().to_epoch_ms());
    Io.Println(datetime.from_epoch_ms(next).to_iso8601());
}
```

The source is embedded in the compiler and VM (`crates/wang-core/stdlib/Cron.wang`).
The implementation is pure Wang, so the interpreter, native AOT, Wasm, and
`.wanglib` share it.

## Supported syntax

- Five fields: `minute hour day-of-month month day-of-week`
- `*`, `?`, lists (`a,b`), ranges (`a-b`), steps (`*/n`, `a-b/n`, `a/n`)
- Month names `JAN`..`DEC`
- Weekday names `SUN`..`SAT`
- Day-of-week `0` and `7` both mean Sunday
- Standard day rule: when both day-of-month and weekday are restricted, either
  may match; when one is `*`, the other controls
- Fixed-offset schedules through `parse_at`

Not supported yet: seconds field, aliases such as `@daily`, and IANA/DST-aware
schedules. Use `datetime` fixed offsets for now.

## Sunday and stepped ranges

Use `0 9 * * 7`, `0 9 * * 0` or `0 9 * * SUN` for the same weekly event.
For example, `cron.parse_at("15 0 * * 0,SUN,7", 480)` fires once on Sunday
at 00:15 UTC+08:00 (Saturday 16:15 UTC), not three times. A restricted
day-of-month still combines with a restricted weekday using OR.

An explicit weekday range uses ascending endpoints 0 through 7. Steps start
at the left endpoint. Only selected values are folded from 7 to 0, then
duplicates are discarded. Thus `5-7/2` means Friday and Sunday, while
`4-7/2` means Thursday and Saturday. `SUN` always spells 0: use `FRI-7`,
not the descending range `FRI-SUN`. Descending ranges and weekday 8 are
invalid. Wildcards still cover 0 through 6; `*/2` selects Sunday, Tuesday,
Thursday and Saturday.

A positive step larger than the remaining span stops expansion at the current
value, including at the int64 maximum. Nonpositive steps are invalid. The
Sunday fix changes no other field bounds. Rebuild programs and archives to
use [the corrected parser](../openspec/changes/expand-weekday-sunday-alias/verification.md);
older versions reject explicit 7. For a mixed deployment, spell Sunday as
`SUN` or `0` and use lists such as `FRI,SUN` for ranges ending in 7.

## API

| Function | Result |
|---|---|
| `parse(expression)` | `CronSchedule` in UTC |
| `parse_at(expression, offset_minutes)` | schedule in a fixed offset |
| `next(expression, from_epoch_ms)` | one next epoch-ms |
| `next_at(expression, from_epoch_ms, offset)` | offset-aware next |
| `matches(expression, epoch_ms)` | boolean |

`CronSchedule` methods: `expression`, `offset`, `with_offset`,
`matches_epoch_ms`, `matches_date`, `next_after`, `next_matches`.

## Matching a minute vs. finding the next one

`matches_epoch_ms` tests the **containing** local minute. Offsets are whole
minutes; -1 ms in UTC still belongs to 23:59 on the previous day. In contrast,
`next_after` and the `next` wrappers skip the containing minute, even at its
exact start. For example, an every-minute rule returns 0 from either -1 or
-60000 ms. Each step of `next_matches` uses the same strict rule.

The search can jump across months, days and hours. It considers at most the
first later minute through 5 × 366 days after that candidate, inclusive.
It stops earlier at the last signed int64 millisecond minute start,
9223372036854720000. From one millisecond before that boundary, an
every-minute rule still returns the boundary. Starting there or later, or
finding no match in the window, triggers the existing
`cron: no match within five years for ...` panic. This is not a saturating API.

Rebuild programs and archives to pick up the
[minute-domain calculation](../openspec/changes/guard-cron-minute-domain/validation.md).
Earlier binaries can miss valid events near the upper limit or evaluate a
shifted minute on the wrong date at either end. No field syntax, timezone
database, `datetime` conversion or public signature changes.

## Test

```powershell
wang run examples\stdlib_datetime_cron.wang
wang test crates/wang-core/stdlib/tests/Cron.test.wang --strict -j 1
wang test crates/wang-core/stdlib/tests/Cron.test.wang --strict --native -j 1
```
