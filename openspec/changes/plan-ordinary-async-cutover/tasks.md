## 1. Baseline review

- [x] 1.1 Inspect the 29 continuation inputs, their callers, both remaining synchronous files and affected IR assertions.
- [x] 1.2 Check source counts against the ledger with the bounded, read-only inventory script.
- [x] 1.3 Specify the target rule, ordered migration, archive fence and rollback.

## 2. Gates still open

- [ ] 2.1 Replace both historical sync callers together with the affected examples and IR assertions.
- [ ] 2.2 Port A–F and verify channel transfer, discarded handles, resumed-parent starts and ancestor-cycle refusal without losing the synchronous cycle control.
- [ ] 2.3 Verify matching and mismatched archives, Windows VM and fresh PE behavior, worker occupancy, release and rollback before removing the old route.
