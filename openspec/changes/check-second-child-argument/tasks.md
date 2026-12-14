## 1. Private changes

- [x] 1.1 Freeze the single LF fixture and its two arm-only predecessor locals.
- [x] 1.2 Add the narrow argument, coverage and ordered lexical checks.
- [x] 1.3 Write checker, cold-reproof and one-worker test witnesses.

## 2. Evidence ([private checker and VM receipt](receipt.md))

- [x] 2.1 Check four static/cold cases and three one-worker cases under a bounded Windows Job in a single private invocation.
- [x] 2.2 Inspect the two live child input values, no second registration on fault, first pin release and exactly one division diagnostic.
- [ ] 2.3 Separately verify public-off refusal and, only with permission, real source, source-free cold archive and correctly paired native PE. Do not treat S3 execution as S3.1 evidence.

The approved invocation (one run, isolated private target):

```pwsh
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test --locked --offline -j2 -p wang-core --lib --test checked_async_child -- --include-ignored --nocapture --test-threads=1 s31_
```

Observed one-worker values for
`crates/wang-core/tests/support/typed_async_serial_argument.wang.txt`:

| Input | Selected value | Observed data | Parent |
| --- | --- | --- | --- |
| 4 | 21 | 28 then 46 | Completed |
| 7 | 28 | 14 then 32 | Completed |
| 4, predicate reversed | not produced | only 28 | Failed |

The isolated worker harness removes the synchronous Join and output checks
from main so it can inspect the actual FIFO, channel and terminal records.
For the last case on a future external run, invert `x > 20` to `x <= 20`
and require a false Join, Failed but not Cancelled, and exactly one value
before receiving the first marker. Do not change the worker's effects.
