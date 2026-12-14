## Source gate

Run `pwsh -NoProfile -File ./openspec/changes/check-unit-scope-failure-pair/verify-source.ps1`. The check compares the full original digest and the exact isolated source. It does not execute Wang.

## Directed checks

Use the isolated compiler and `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_scope_failure unit_scope_drain`. Check the ordinary sibling remains linked, the second publisher cannot borrow the first permission, release IDs cannot be substituted, and lost publication wakes the driver even after the first observer has been received. Exercise resource refusal separately from ordinary nested panic.

Run `crates/wang-core/tests/support/typed_unit_scope_failure.wang.txt` in source VM, cold with loose source absent, and self-linked Win64 PE. Require success, exactly one stdout line `failure propagated without cancelling sibling` and exactly one stderr line `wang: task panic: nested-resumable-fault`, both newline terminated. The original assertions must run; output alone cannot prove ordering. Bound all invocations, wait for process cleanup and retain the earlier status-only and drain controls.

## Integrated C2c receipt (Windows on Foshan)

- Exact code tested 907c7c393de0b59eea0a74b0573e17d71b104e2e, regenerated COFF 2E4F1F7623F867A8C9137A645C42B6797E79AC015DD7EE9F368A3642D33C8845, experimental CLI 4338E35C288A00B7BE6DA556B6DCCA539E399D8788C6657A25E68AB0588DBC58, flag-off CLI A143FC3A6BBB8B15103D400A68159F9BDC8E1864802098F6A00A323D9A31C32D (SHA-256). 41 exact core focused tests passed (4 child, 22 source, 11 archive, 2 proof mutation, 4 scoped scheduler); no core sources changed during the later AOT test-only borrow repair. One actual focused native lowering test then passed.
- C-only one affected rerun passed all 12, preserving the first committed observation under second failure; exactly two intentional leaf panics in the two healthy cases, zero in the 10 abort paths. VM scoped tests likewise verify partial commit and a valid Failed observer. The native C root cleanup is modeled, not a generated PE fault injection.
- Actual healthy scenario (expected nested task failure plus healthy sibling) produced exactly one stderr "wang: task panic: nested-resumable-fault" and stdout "failure propagated without cancelling sibling" independently in source VM, source-removed cold package, and the real self-linked Windows PE. The nested Ready drain control still passed source VM and PE. Own processes all terminated; no newly observed Wang leftovers.
- Same-source flag-off 22 + 11 focused checks and original whole legacy scope source VM and PE passed. The ABI2 reader rejected the true experimental package before parsing, and C2b ABI3 on checked source reproof before any install. The original ancestor subsection has not been converted; no full original scope migration, defaults, main, new public ABI or cross-platform gate is claimed.
