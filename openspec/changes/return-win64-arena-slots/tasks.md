## 1. Private Win64 backing

- [x] 1.1 Trace operations 228-234, frame/ref ownership and the unrecycled large Wang heap class.
- [x] 1.2 Pair the array allocator, guard doubling and byte count, preserve frame identity, rejection and post-End behavior.
- [x] 1.3 Add a standalone allocator ledger fixture and coordinate shared Wang/VM controls in the companion change.

## 2. Integration gates (not claimed by the source change)

- [ ] 2.1 Run the x64 MSVC fixture under a bounded private job; check allocator pairing, injected refusal, stale reference and 256-cycle peak.
- [ ] 2.2 Rebuild matching runtime-types, run the coordinated local fixture through the real default PE and VM, and verify process retirement.
- [ ] 2.3 Review evidence and merge with the coordinated ownership specification and guide. Hosted and other platforms remain outside the Windows receipt.
