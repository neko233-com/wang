## 1. Implementation

- [x] 1.1 Add checked unsigned initialization and nominal field and literal-index validation.
- [x] 1.2 Place naturally aligned child and scalar fields, keep old hashes and reject unproved packed storage.
- [x] 1.3 Pack and project unsigned values in the VM and Cranelift; add focused fixtures and document scope.

## 2. Windows acceptance

- [ ] 2.1 Run the unsigned, fixed-array, nested and established value-struct Rust groups, checking padding, hashes, bounds and refusal spans.
- [ ] 2.2 Check logical layouts and exact output on source VM, isolated cold ABI2 and a self-linked Win64 executable; run the fixture's strict test.
- [ ] 2.3 Confirm refusal of negative/narrowing operands, over-capacity layouts and eight-byte packed rows. Check fixture formatting and scoped specifications.
