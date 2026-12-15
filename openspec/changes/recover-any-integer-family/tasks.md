## 1. Implementation

- [x] 1.1 Use a lossless checked integer recovery rule and restore the VM target tag.
- [x] 1.2 Extend same-function native literal provenance to unsigned integers without guessing from bits.
- [x] 1.3 Add boundary tests, an ordered-comparison consumer and the language reference.

## 2. Targeted Windows checks

- [x] 2.1 Verify the shared range and VM tags plus scoped native acceptance and compile-only refusals, including the adjacent signed cases.
- [x] 2.2 Compare the healthy source, isolated source-free ABI 2 archive and default native PE with the independent output oracle.
- [x] 2.3 Validate `recover-any-integer-family` with OpenSpec strict.

Use one scoped Rust group: `cargo test --locked --offline -j2 -p wang-core -p wang-aot --lib -- --test-threads=1 any_integer_recovery_ native_any_signed_`. Reject cases are compiler or pure decision checks only. Use `tests/fixtures/native-any-integer.wang` for the three consumers. Expect the four lines `255`, `127`, `18446744073709551615`, `1`, each with a final LF.

See [verification.md](verification.md) for the measured scope and artifact hashes.
