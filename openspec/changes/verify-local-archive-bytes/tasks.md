## 1. Source

- [x] 1.1 Reuse the production checker and ordinary encoder, stopping nonlocal imports before resolution.
- [x] 1.2 Add the explicit CLI and comparison evidence with complete byte and EOF decisions.
- [x] 1.3 Add scoped in-process consumer tests, [usage](../../../docs/verify-lib.md) and the protocol boundary.

## 2. Targeted verification

- [x] 2.1 Validate this change strictly and run only `cargo test --locked --offline -j 2 -p wang-cli --bin wang verify_lib::tests::`.
- [x] 2.2 Exercise a real ordinary package, equal and changed reference bytes, then restore. Check hashes and confirm no hook execution or publication by verification.
- [x] 2.3 Observe nonlocal refusal without Git activity and record the separate mismatch and unverified outcomes, process cleanup and limitations.
