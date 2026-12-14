## Source gate

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-scope-ancestor/verify-source.ps1`. This compares the unchanged scope digest and the exact extraction without running Wang.

## Directed checks

With the isolated compiler use `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_scope_ancestor unit_scope_failure unit_scope_drain`. Derive the typed negative from the positive source in memory: substitute a direct await of slot 1 with its own exhaustive nominal match. Require the exact byte span of that await, including after a multibyte prefix or role-preserving rename. No package, executable or runnable plan should be published for this source.

Run `crates/wang-core/tests/support/typed_unit_scope_ancestor.wang.txt` with source VM, source-absent cold package and matching self-linked Windows PE. Require exit 0, one stdout line `ancestor join delivered false` terminated by a newline, empty stderr and bounded cleanup. Preserve the original assertions. Exercise a missing submission, a forged selected ancestor and cancellation independently; inspect actual waiter, delivery, frame and scope accounting, not just output. No generic cancellation of other targets to force completion.

## Combined local receipt (Foshan Windows x64)

Exact source cb0cdd75e345320fe207ba78fcae8f5b10e57cdc plus rebuilt runtime object 5E31364E567E70C95311E1C83EBF3AF7DDCA0B240CD9DD563088803913085567. Typed CLI 6BF6AF265C2F83B791200E5BDFC6CBBF4C4EE0933015C557D46FFCA256EB96AC, static-off CLI 3C31307D97EB3656082F0EE5C76D08576DC46441549465C94BF649432A11DAB3. C3 cold package C676A0F81CDC9F96650FB346888676E4E003ACC2407CCD564D9EE1B7DED48B24.

Focused Rust groups: exact checker 3, graph identity 2, scoped VM scheduler 6, cold archive 12 and Win64 lowering 1. Actual VM/cold/self-linked PE matched exactly one ancestor observer success and no stderr. Actual VM/PE retained one sibling failure message and sibling completion. ABI2 refused ABI3; earlier ABI3 C2c independently rejected unsupported Unit continuation before install. The same source flag-off passed all 25 checker tests and ran unchanged legacy scope in VM and PE. Bounded private jobs reaped every fixture process. This is an isolated experimental slice, not combined all-typed scope, default activation or a new complete fixture.
