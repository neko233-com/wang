## 1. Implementation

- [x] 1.1 Preserve the key and item separately for a successful iteration, without changing the cursor on failure.
- [x] 1.2 Use immutable backing for the complete callback argument group and copy successful return text before the borrow ends.
- [x] 1.3 Add public-entry integration cases and a standalone C host for the corrected build.

## 2. Windows acceptance

- [ ] 2.1 Run the focused `wang-embed --test string_lifetime` group under the local process deadline.
- [ ] 2.2 Build the matching Windows DLL and run the bounded C11 host against it. Record exact compiler and process outcomes; do not treat Rust-only evidence as a C client run.
