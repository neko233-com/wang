# Built-in datetime

`datetime` is part of the Wang standard library, not an external package. A
fresh project can import it without a `wang.toml` dependency:

```wang
import datetime;

fn main() {
    let now = datetime.now();
    io.println(now.format("yyyy-MM-dd HH:mm:ss"));
}
```

The source is embedded in the compiler and VM (`crates/wang-core/stdlib/datetime.wang`),
so `wang run`, native AOT, Wasm bundles, and `.wanglib` archives all use the same
implementation.

## Model

- `DateTime` = UTC epoch milliseconds + a fixed offset in minutes.
- Calendar fields are derived from the instant; `plus_*` and `with_*` return a
  new value instead of mutating.
- Proleptic Gregorian calendar, leap years, month lengths, day-of-year, and ISO
  day-of-week.
- Named IANA zones, DST transitions, leap seconds, chronology calendars, and
  locale-specific names are `[planned]`. Use fixed offsets for now.

## Top-level functions

| Function | Result |
|---|---|
| `now()` / `now_at(offset_minutes)` | current instant in UTC / fixed offset |
| `from_epoch_ms(ms)` / `from_epoch_ms_at(ms, offset)` | construct from an instant |
| `of(year, month, day, hour, minute, second)` | UTC calendar fields |
| `of_at(..., offset_minutes)` | fields in a fixed offset |
| `parse(text, pattern)` / `parse_at(text, pattern, offset)` | strict pattern parser |
| `parse_iso(text)` | ISO-8601 parser |
| `duration_of_millis` / `duration_of_seconds` | `Duration` constructors |
| `duration_between(start, end)` | signed `Duration` |
| `is_leap_year(year)` / `days_in_month(year, month)` | calendar helpers |
| `days_from_civil` / `civil_from_days` | epoch-day conversion |
| `floor_div` / `floor_mod` | safe calendar arithmetic |

## Formatting tokens

`yyyy`, `yy`, `MMMM`, `MMM`, `MM`, `M`, `dd`, `d`, `HH`, `H`, `hh`, `h`, `mm`,
`m`, `ss`, `s`, `SSS`, `SS`, `S`, `EEEE`, `EEE`, `E`, `ZZ`, `Z`, `a`, and
`'quoted literals'`.

Parsing accepts the same tokens, ISO-8601 (`Z`, `+08:00`, fractional seconds),
fixed-offset zones, and 12-hour AM/PM.

## `DateTime` methods

Field getters, `day_of_week` (1=Monday .. 7=Sunday), `day_of_year`,
`plus_days`, `minus_days`, `plus_hours`, `plus_minutes`, `plus_seconds`,
`plus_millis`, `with_date`, `with_time`, `with_offset`, `to_utc`,
`is_before`, `is_after`, `equals`, `format`, `to_iso8601`, `to_date_string`,
`to_time_string`, `to_epoch_ms`, `offset`.

## `Duration` methods

`to_millis`, `to_seconds`, `to_minutes`, `to_hours`, `to_days`, `plus`, `minus`,
`negate`, `is_zero`, `format`.

## Test

```powershell
wang run examples\stdlib_datetime_cron.wang
wang test examples\tests.wang -j 8
```
