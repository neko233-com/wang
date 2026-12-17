# Checked ordinary JSON float conversion (prospective FOSHAN gate)

Use the same exact source for ordinary CLI source VM, isolated server ABI2
cold VM, and standalone stock Win64 PE. Build just one new Types role in
a supervised private stage before any PE. Pin changed source, new object
marker/hash/strong checked symbol, unchanged ordinary FS, Sync and Log
roles, exact CLI and each artifact. No hosted fallback. After the source
runs, the cold and native working directories contain no loose Wang source.
Use new Wang homes and no package or network dependency other than the
already embedded `os` module.

No selector: exit 0, exact ASCII stdout `json-f64-input\njson-f64: ok\n`.
The first marker must occur only once. Successful cases use raw bit words:
Unicode-trimmed negative zero, exact scientific 125, signed overflow and
underflow, canonical NaN text, an integer above 2^53 and a finite subnormal.

Run each negative selector through the same artifact and bounded Job, with
no stdout and no suffix diagnostic:

| Argument | All selected routes must report |
|---|---|
| `bool`, `null`, `array`, `object`, `nonfinite` | `json value is not a number` |
| `suffix` | ``cannot parse ` 12.5e-1x ` as f64`` (including both spaces) |

For `outside`, the source VM and cold VM should successfully emit
`json-f64: vm-wide\n`. Only native refuses with
`JSON float text is outside the verified native decimal range` and no stdout.
No route may coerce to zero or produce the wrong finite value. Treat the
normal cold archive installation notice separately. Require physical
dual EOF, expected exit code (0 or 1), final Active=0, no forced runtime,
and exact task-owned temporary cleanup. These are bounded cases, not claims
of native parity for arbitrary valid decimal strings or JSON wire parsing.
