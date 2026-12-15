# Built-in datetime

`datetime` is part of the Wang standard library, not an external package. A
fresh project can import it without a `wang.toml` dependency:

```wang
import datetime;

fn main() {
    let now = datetime.now();
    Io.Println(now.format("yyyy-MM-dd HH:mm:ss"));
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
| `parse_iso(text)` | validated [fixed-offset ISO subset](#iso-input-accepted-by-parse_iso) |
| `duration_of_millis` / `duration_of_seconds` | `Duration` constructors |
| `duration_between(start, end)` | signed `Duration` |
| `is_leap_year(year)` / `days_in_month(year, month)` | calendar helpers |
| `days_from_civil` / `civil_from_days` | epoch-day conversion |
| `floor_div` / `floor_mod` | safe calendar arithmetic |

## ISO input accepted by `parse_iso`

This is a fixed-offset calendar subset, not the full ISO standard. It trims
outer whitespace and requires ASCII digits and the indicated separators:

- `yyyy-MM-dd` at midnight UTC. The year is 0000–9999. The month and day
  must exist in the proleptic Gregorian calendar.
- The same date followed by `T` or one space and `HH:mm:ss`. Hours range
  from 00 to 23; minutes and seconds from 00 to 59. A decimal point starts
  a fraction of one or more digits. The first three digits give milliseconds,
  padded with zeroes if short and truncated without rounding if longer.
- Only a clock may be followed by `Z` or a signed offset: `±HH`, `±HHMM`
  or `±HH:MM`, using hours 00–23 and minutes 00–59. This describes a
  numeric offset, not a real-world zone lookup. Omitting the suffix means UTC.

For example, `datetime.parse_iso("1970-01-01T05:30:00.98765+0530")` has
epoch millisecond 987 and offset 330 minutes. `to_iso8601()` still prints
whole seconds; use `format("yyyy-MM-dd'T'HH:mm:ss.SSSZZ")` to include milliseconds.

**Migration:** invalid inputs panic. Older versions silently turned
`2023-02-29` into March 1, wrapped `25:15:00` into 01:15 on the same day,
or ignored trailing text after fractional digits. Correct the source data;
use `00:00:00` on the next date instead of `24:00:00`, and write `+08`
rather than `+8`. A bare decimal point, incomplete offset, out-of-range field
or unconsumed suffix is not accepted. The general pattern parser, calendar
constructors and arithmetic have not changed.

[Focused Windows checks and negative cases](../openspec/changes/validate-iso-calendar-fields/verification.md)

## Formatting tokens

`yyyy`, `yy`, `MMMM`, `MMM`, `MM`, `M`, `dd`, `d`, `HH`, `H`, `hh`, `h`, `mm`,
`m`, `ss`, `s`, `SSS`, `SS`, `S`, `EEEE`, `EEE`, `E`, `ZZ`, `Z`, `a`, and
`'quoted literals'`.

Parsing accepts the same tokens, ISO-8601 (`Z`, `+08:00`, fractional seconds),
fixed-offset zones, and 12-hour AM/PM.

### Fractions of a second

Pattern fractions count decimal places, not raw milliseconds. The formatter
drops less precise digits without rounding; `parse` and `parse_at` read the
matching precision. For instance, one millisecond before the epoch becomes
`1969-12-31 23:59:59.9` with `yyyy-MM-dd HH:mm:ss.S` in UTC. Reading it back
gives -100 ms, not -1 ms or zero.

| Token | Example input | Fraction in milliseconds |
| --- | --- | ---: |
| `S` | `9` | 900 |
| `SS` | `09` | 90 |
| `SSS` | `009` | 9 |

**Migration:** a single unquoted `S` now consumes one ASCII digit. It no
longer reads up to three digits as a raw millisecond value. If your input
has two or three decimal places, use `SS` or `SSS`, respectively. If it
stored raw milliseconds, pad to three digits and use `SSS`: write `009`
for 9 ms. With `S'7'`, `97` now means nine tenths followed by a literal 7.
A missing digit, a non-digit or an unmatched suffix causes a panic.
`parse_iso` keeps its separate variable-width rule.

[Fraction examples and independent reference](../openspec/changes/parse-datetime-tenths/validation.md)

### Month and weekday names in patterns

Use the exact English spelling emitted by `format`. A token identifies the
form, not the number of characters to read. For example, both `May` and
`September` match `MMMM`. The next field starts after the whole name.

```wang
import datetime;

fn main() {
    let pattern = "yyyy'年'MMMM dd EEEE";
    let t = datetime.parse("2024年September 01 Sunday", pattern);
    Io.Println(t.to_date_string()); // 2024-09-01
    Io.Println(t.format("EEE, dd MMM yyyy")); // Sun, 01 Sep 2024
}
```

- `MMM` and `MMMM` read abbreviated and full months. `EEE` and `EEEE` read
  abbreviated and full weekdays. `E` reads one ASCII digit, Monday (1) to
  Sunday (7). Weekdays are labels: a valid label never changes the date,
  even if the date falls on a different weekday.
- Quote literal text containing pattern letters, as in `yyyy-MM-dd'T'HH:mm`.
  Quoted text and ordinary separators must match exactly by Unicode scalar.
  Embedded NUL counts as data. A decomposed accent does not match its
  precomposed form.
- Input normally uses the same outer whitespace trimming as `string.Trim()`.
  If either edge of the pattern specifies literal whitespace, quoted or
  not, neither edge of the input is trimmed. For instance `yyyy' '` needs
  the space after the year.

**Migration:** unknown names, invalid weekday labels, missing or mismatched
literals, unclosed quotes and extra text now panic. Older versions could
substitute January or ignore a suffix. Correct the input rather than
relying on a partial match. Numeric date arithmetic and `parse_iso` are
unchanged; these token checks do not add ISO field validation to patterns.

[Focused fixture and Windows acceptance criteria](../openspec/changes/match-datetime-pattern-tokens/validation.md)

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

```pwsh
wang run examples/stdlib_datetime_cron.wang
wang test crates/wang-core/stdlib/tests/datetime.test.wang --strict -j 1
wang test crates/wang-core/stdlib/tests/datetime.test.wang --native --strict -j 1
```
