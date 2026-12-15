## 1. Contract and source

- [x] 1.1 Specify the checked integer leaf rule, the float64 control and the unchanged range boundary.
- [x] 1.2 Share width-specific materialization across the interpreter and Cranelift without changing casts or SIMD storage.
- [x] 1.3 Add a normal bit-exact fixture for neighboring midpoints, signs, four lanes and a 0–3 word scalar tail.

## 2. Focused verification

- [ ] 2.1 Compare source VM, source-free ABI 2 archive VM and default self-linked AMD64 output with the independent oracle.
- [ ] 2.2 Validate this change and the type-system-generics specification in strict mode.
