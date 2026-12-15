## 1. Implementation

- [x] Add bounded normal cold-prefix facts and reuse existing diagnostics without changing the opaque policy.
- [x] Share the existing healthy sources and add private proof witnesses and checker-only order, rank and qualified-identity controls.

## 2. Verification

- [ ] Run only `checker::initialization::root_proof::tests::` from `wang-core --lib`, and the named `cold_root_facts` and `global_interface_store` integration targets in a separately authorized gate. These are checking and proof tests, not user program executions.
- [ ] Validate `prove-cold-root-nominal-and-bool` and canonical `language-core` in strict mode.
