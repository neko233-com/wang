## Source gate

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-scope-failure-pair/verify-source.ps1`. The check compares the full original digest and the exact isolated source. It does not execute Wang.

## Directed checks

Use the isolated compiler and `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_scope_failure unit_scope_drain`. Check the ordinary sibling remains linked, the second publisher cannot borrow the first permission, release IDs cannot be substituted, and lost publication wakes the driver even after the first observer has been received. Exercise resource refusal separately from ordinary nested panic.

Run `crates/wang-core/tests/support/typed_unit_scope_failure.wang.txt` in source VM, cold with loose source absent, and self-linked Win64 PE. Require success, exactly one stdout line `failure propagated without cancelling sibling` and exactly one stderr line `wang: task panic: nested-resumable-fault`, both newline terminated. The original assertions must run; output alone cannot prove ordering. Bound all invocations, wait for process cleanup and retain the earlier status-only and drain controls.
