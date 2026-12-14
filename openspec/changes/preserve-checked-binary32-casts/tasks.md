## 1. Implementation

- [x] 1.1 Retain the explicit binary32 cast and original scalar operand category in checked Compute.
- [x] 1.2 Lower direct conversions in the VM and Cranelift, preserving existing ABI and refusal boundaries.

## 2. NEKO233 Windows x64 verification

- [x] 2.1 `cargo test --locked --offline -p wang-core -p wang-cli --test checked_binary32_casts`: 3/3. Source VM, a built and loaded `.wanglib`, and an executed default standalone Win64 PE each printed `4607182418800017408`, `1585446913` and `1593835521`.
- [x] 2.2 `wang test tests/checked-binary32-casts.test.wang --strict` and `--native --strict`: 2/2 each, 0 unsupported. Verify float ties, underflow, signed zero, near-overflow midpoint, NaN, signed/unsigned integer ties, original precision through binary64 contexts and one operand evaluation. Existing remainder and Boolean cast fixtures: 5/5 each in strict VM/native, 0 native unsupported. Unsupported Boolean and string operand diagnostics are covered by the Rust checker test.
- [x] 2.3 `wang format tests/checked-binary32-casts.test.wang --check`, strict validation of this OpenSpec change and type-system-generics, and `git diff --cached --check`.

No full stable gate or other platform runs claimed by this focused change.
