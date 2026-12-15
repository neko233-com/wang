# Focused validation: cron minute domain

This is a validation plan, not a pass report. Use the compiler rebuilt with
[the exact cron source](../../../crates/wang-core/stdlib/cron.wang), not a
previous binary or an edited import. Record the CLI and dependency hashes;
verify that the compiled-in module bytes and archived source agree.

## Independent Gregorian reference

A Gregorian cycle is 146097 days: an exact multiple of seven. The fixture does
not match by year, so reduce each instant **after** applying its minute offset
in arbitrary-precision integer arithmetic:

`local = (epoch_ms + 60000 × offset) rem 12622780800000`.

Read that reduced timestamp as UTC with an independent calendar (for example
`DateTimeOffset.FromUnixTimeMilliseconds`). Use a signed remainder for the
dates below. Either remainder convention gives the same month, day, weekday
and clock. Do not convert unreduced int64 instants to floating point.

- For a successor add `60000 - (second × 1000 + millisecond)` to the original
  timestamp in wide arithmetic. Scan successive 60000-ms increments using
  the reference calendar until the required fields match. Use no Wang
  month, day or hour jumps. Apply this rule repeatedly for the last three
  events from INT64_MAX minus 180000 ms.
- The upper endpoint at +480 maps to Sunday 2194-08-17 15:12:55.807. The
  lower endpoint at -480 maps to Sunday 1745-05-16 08:47:04.192. Neither
  schedule matches its input in UTC. With offsets INT32_MAX and INT32_MIN
  the respective local dates are 2277-09-09 09:19 and 1662-04-23 14:39.
- The final searches hit Monday 1745-05-17 09:05 (offset -480) and Monday
  2194-08-04 06:20 (offset +345). The latter starts on July 23, before
  the allowed month.
- Static refusal boundary only: the strict successor after the last start
  would be minute 153722867280913. Its product 9223372036854780000 exceeds
  INT64_MAX, so the loop guard rejects it before conversion. Do not launch
  a no-match panic for this gate.

The [fixture](../../../tests/fixtures/cron-minute-domain.wang) must emit
16 lines, LF after every line, UTF-8 without BOM (185 bytes), SHA-256
`6AD51791D3E08EB23E445EECEA8E801336B9520C1EBAD401017CD4FCA82723BC`:

```text
-60000
0
0
-9223372036854720000
9223372036854720000
true
false
true
false
true
true
9223372036854600000
9223372036854660000
9223372036854720000
-9223372036767300000
9223372035707700000
```

## Windows group

Use PowerShell 7 and dedicated, bounded Jobs with pre-execution enrollment,
captured exit status, stdout and stderr EOF, and zero remaining members.
The following are the individual arguments, not a full-repository gate:

```powershell
wang test crates/wang-core/stdlib/tests/cron.test.wang --strict -j 1
wang test crates/wang-core/stdlib/tests/cron.test.wang --strict --native -j 1
wang run examples/stdlib_datetime_cron.wang
openspec validate guard-cron-minute-domain --strict
openspec validate stdlib-cron --type spec --strict
```

- Check only the module, test and fixture with `wang format . --check` in
  a directory containing exact copies of just those three files. Require
  13 tests in each test mode, zero skipped, and the
  [existing example baseline](../match-datetime-pattern-tokens/verification.md)
  (five LF lines, 86 bytes) from the normal VM consumer.
- In an otherwise empty scratch directory copy the fixture to `main.wang`,
  with fresh per-run state and an independent empty cold directory. Run
  `wang run main.wang`, `wang build-lib main.wang -o app.wanglib` and
  `wang build main.wang --no-plugins -o out`. Verify the ABI2 archive entry
  and cron bytes and the AMD64 PE header. Move the staged source aside,
  copy only the archive to the cold directory, then use
  `wang run app.wanglib` there and execute `out/main.exe` directly in its
  own directory. Compare each application's stdout byte for byte with the
  reference; allow only the documented cold installation notice on stderr.
  Keep raw process and artifact evidence. No old-binary, panic-path,
  generated-sweep or cross-platform runs.
