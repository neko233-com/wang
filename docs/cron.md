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

The source is embedded in the compiler and VM (`crates/wang-core/stdlib/cron.wang`).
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

`next_after` jumps by month, day, hour, and minute instead of scanning every
minute; a monthly boundary is milliseconds, not seconds.

## Test

```powershell
wang run examples\stdlib_datetime_cron.wang
wang test examples\tests.wang -j 8
```
