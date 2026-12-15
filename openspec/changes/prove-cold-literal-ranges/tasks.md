## 1. Implementation

- [x] Use the checked i64 Range operands and scopes with a bounded resource allowance; preserve fallback and root transaction boundaries.
- [x] Add static checker witnesses for empty and bounded paths, early return, a true-gate order diagnostic, and conservative failure without committed facts.

## 2. Verification

- [ ] Run only the four test cases under `checker::initialization::root_proof::ranges::tests::`; no fixture executes Wang source.
- [ ] Validate this change and canonical `language-core` in strict mode.
