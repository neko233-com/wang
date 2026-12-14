## Source gate

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-scope-ancestor/verify-source.ps1`. This compares the unchanged scope digest and the exact extraction without running Wang.

## Directed checks

With the isolated compiler use `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_scope_ancestor unit_scope_failure unit_scope_drain`. Derive the typed negative from the positive source in memory: substitute a direct await of slot 1 with its own exhaustive nominal match. Require the exact byte span of that await, including after a multibyte prefix or role-preserving rename. No package, executable or runnable plan should be published for this source.

Run `crates/wang-core/tests/support/typed_unit_scope_ancestor.wang.txt` with source VM, source-absent cold package and matching self-linked Windows PE. Require exit 0, one stdout line `ancestor join delivered false` terminated by a newline, empty stderr and bounded cleanup. Preserve the original assertions. Exercise a missing submission, a forged selected ancestor and cancellation independently; inspect actual waiter, delivery, frame and scope accounting, not just output. No generic cancellation of other targets to force completion.
