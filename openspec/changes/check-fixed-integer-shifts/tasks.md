## 1. Implementation

- [x] Bind the two checked Math calls to the original width, one literal count, and one runtime operand.
- [x] Lower the shared checked semantics in the VM and Cranelift and retain Math policy.
- [x] Add the exact checked-integer and healthy cross-route fixture sources.

## 2. Verification

- [ ] Run the four focused Rust checker/IR tests; rejected fixtures are not executed.
- [ ] Compare one healthy fixture in source VM, isolated source-free ABI 2, and a newly self-linked Win64 PE.
- [ ] Strict-validate this one OpenSpec change and the canonical foundation spec.
