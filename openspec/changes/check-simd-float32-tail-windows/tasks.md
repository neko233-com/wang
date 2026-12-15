## Implementation

- [x] Bind the explicit checked Simd tail calls, their original ordered operands and byte-window policy.
- [x] Implement logical-length and complete-window validation in the VM and fixed-width native branches.
- [x] Add a lawful raw-edge fixture and static checker and native width/structure assertions.

## Verification

- [ ] Run three scoped core checking tests and one exact Win64 object-only test.
- [ ] Compare the healthy source, source-free ABI 2 and true Win64 PE paths on one frozen default build.
- [ ] Strict-validate this change and its affected specification once, with canonical integration owned separately.
