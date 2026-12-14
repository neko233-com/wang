## Implementation tasks

- [x] Preserve separate checked float and integer vector types and immediate lane validation.
- [x] Execute the same checked operations through the VM and Cranelift with a private Wang call ABI.
- [x] Reject invalid lanes, mixing, unsupported storage, boxing, signatures, comparison and formatting.
- [x] Verify first-batch edge cases and actual packed instructions on Windows x64.
- [x] Document the boundary and update capability discovery.
- [ ] Independently validate the supported path on other target architectures; this Windows-first change does not claim that evidence.
