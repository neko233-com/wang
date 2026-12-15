## 1. Source

- [x] 1.1 Pass the checked result at VM extern dispatch with a default delegate for existing Rust hosts.
- [x] 1.2 Check successful embedded replies and document the unchanged C ABI, error distinction, ownership and effect boundary.
- [x] 1.3 Add a focused linked host fixture for scalar channels, retry, old result ownership and changed signatures.

## 2. Windows proof

- [x] 2.1 Run `cargo test --locked --offline -j 2 -p wang-embed --test callback_returns` once on the approved Windows candidate and retain the scoped receipts.
- [x] 2.2 Validate `openspec validate check-embed-callback-results --strict` and `openspec validate embed-value-handles --type spec --strict` offline.
