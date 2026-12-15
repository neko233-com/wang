## 1. Implementation

- [x] Share the exact domain and binary64 bit rule between the VM and Cranelift lowering; keep the fallback and operand evaluation unchanged.
- [x] Add the word/domain tests, ordinary runtime fixture, and canonical specification.

## 2. Verification

- [ ] Run the two targeted Rust numeric tests.
- [ ] Compare the ordinary fixture in source VM, isolated source-free ABI 2, and an actual default Win64 PE.
- [ ] Strict-validate the specific OpenSpec change and foundation spec.
