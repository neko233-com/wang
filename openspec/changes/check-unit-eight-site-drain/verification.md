## Read-only source gate

`pwsh -NoProfile -File ./openspec/changes/check-unit-eight-site-drain/verify-source.ps1` checks the normalized control hash and exact source migration. It does not compile or execute the source.

## Directed checks, not receipts

- `cargo test -j 2 -p wang-core --test checked_unit_await --lib unit_capacity` in the isolated typed build: check the source, exact ID and transfer invariants, PC9 and spill 13 refusal, and mutations of the registered graph itself.
- In the bounded combined harness check source VM, cold ABI3 with loose source unavailable and default self-linked Win64 PE independently. Expect exactly eight stdout lines: 0, 1, 2, 3, 4, 5, 6, 39. Empty stderr; no final line before the eighth terminal. Ensure the process actually drains rather than joining the observer in the test source.
- Observe the final incoming mask 4095 in a controlled VM test and prove that an earlier ticket cannot execute PC8. Check wrong native registration width, owner bit, target, unused arguments, edges, release-only routing and all twelve spill words. Authenticate the matching COFF object.
- Run the original source under the flag-off compiler. Confirm the typed input rejects when disabled, ABI2 refuses the typed package, and an older B2-only ABI3 reader rejects the unsupported graph upon recheck. Retain distinct receipts, bounded timeouts and final waits on owned process trees.

## Foshan integrated B3 receipt

- Exact tested SHA dae2f941528422f25933978fbb05dcd981c1a93b; isolated Win64 COFF SHA-256 3D659B4FF6C509DB051F47E527F1BB7932D9C7B9AEB3E9DB726EDE64FB9A2F11; enabled CLI B7CA47AD6CE145F5C2D797450F5EE3D5AC983DF0AB2F835A5A0E5BA391577DD5; flag-off CLI F40DBA995867ADA6EBD24A5E987B7ABCC84976C1434655218C4D57ED90D40C0F.
- Focused Rust: 4 child, 13 source Unit, 7 archive, 1 capacity corruption group, 9 scheduler, and 6 native descriptor tests, 40 total. The VM held the ready ticket through all eight epochs, checked all 12 live scalar slots, refused earlier ticket replay and an invalid ninth site, and let the existing root drain reap the observer. The bounded independent MSVC probe checked 20 bad admissions and the distinct ready/cancelled/failed and parked-cancel paths before integration.
- The migrated source ran in VM, its own ABI3 archive ran without loose source, and the real self-linked Win64 PE ran: exact stdout 0, 1, 2, 3, 4, 5, 6, 39 (one per line); stderr empty apart from the exact ordinary archive installation notice. A previous three-site control also passed VM and PE. No owned Wang leftovers.
- Same-source flag-off 4 + 13 + 7 Rust checks passed; original sequence limit still passes VM and Win64 PE. ABI2 rejects the archive before parse/install. B2 ABI3 independently rechecks the source and rejects the unsupported >3 route before install. No change in default, production public ABI, cross-platform gates or main; migration count is 10 of 29 in these laboratory sources.
