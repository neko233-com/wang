## 1. Implementation

- [x] Reuse checked signed Range bounds and exact loop transfers in the existing cold proof.
- [x] Cover ordinary i32 and retained i64, nested transfer and lexical scope, budget checks, early return, and rollback using checker-only fixtures.

## 2. Verification

- [ ] Run the seven `checker::initialization::root_proof::ranges::tests::` unit tests only; they do not execute Wang source.
- [ ] Run strict validation of this change and canonical `language-core`.
