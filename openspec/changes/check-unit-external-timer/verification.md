## Focused checks

From the repository root run `pwsh -NoProfile -File ./openspec/changes/check-unit-external-timer/verify-source.ps1`. This compares the conversion to the two unmodified CLI controls; it does not execute them. Use `cargo test --offline --locked -j2 -p wang-core --lib --test checked_unit_await -- unit_external_timer_` in the coordinated Windows build. The enabled build must reprove a single PC, targets 0x10000, no outgoing edge or spill, and 3 + 1 distinct root receipts. Recheck default-off rejection and the distinct nested and eight-PC single-capture controls separately.

## Whole-source oracle

Use a bounded process per VM, source-absent cold package and matching native executable. The invalid delays are runtime results, not compile-time failures. Require a clean exit and no unowned workers. Time out and reap only the owned process on failure. The listed values are expectations, not a run receipt.

`task_after_ms` expected lines:

```
zero ready
deadline ready
deadline cancelled
scope drained
main released final handle
deadline ready
```

`task_after_ms_dynamic` expected lines:

```
40
0
-1
resumable received range rejection
60001
ordinary worker continued
-2147483648
60000
dynamic deadlines drained
```
