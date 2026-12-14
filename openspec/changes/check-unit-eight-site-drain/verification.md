## Read-only source gate

`pwsh -NoProfile -File ./openspec/changes/check-unit-eight-site-drain/verify-source.ps1` checks the normalized control hash and exact source migration. It does not compile or execute the source.

## Directed checks, not receipts

- `cargo test -j 2 -p wang-core --test checked_unit_await --lib unit_capacity` in the isolated typed build: check the source, exact ID and transfer invariants, PC9 and spill 13 refusal, and mutations of the registered graph itself.
- In the bounded combined harness check source VM, cold ABI3 with loose source unavailable and default self-linked Win64 PE independently. Expect exactly eight stdout lines: 0, 1, 2, 3, 4, 5, 6, 39. Empty stderr; no final line before the eighth terminal. Ensure the process actually drains rather than joining the observer in the test source.
- Observe the final incoming mask 4095 in a controlled VM test and prove that an earlier ticket cannot execute PC8. Check wrong native registration width, owner bit, target, unused arguments, edges, release-only routing and all twelve spill words. Authenticate the matching COFF object.
- Run the original source under the flag-off compiler. Confirm the typed input rejects when disabled, ABI2 refuses the typed package, and an older B2-only ABI3 reader rejects the unsupported graph upon recheck. Retain distinct receipts, bounded timeouts and final waits on owned process trees.
