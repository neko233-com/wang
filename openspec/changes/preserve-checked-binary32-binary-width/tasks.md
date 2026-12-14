## 1. Implementation

- [x] Keep the checked width of typed scalar binary32 add/subtract/multiply/divide before widening.
- [x] Lower real binary32 operations in both backends without changing the scalar carrier, genuine mixed precision, contextual literal rules, or standalone negation. A binary operand hint can pass through exact negation.

## 2. NEKO233 Windows x64 evidence

- [x] `cargo test --locked --offline -p wang-core -p wang-cli --test checked_binary32_operations --test checked_binary32_casts`: six tests passed. The new source VM, built/loaded `.wanglib` VM and newly generated, executed standalone PE all printed `4715268809856909312 / 0 / 9223372036854775808 / 9218868437227405312`. The exact baseline `9b16440` gave 16777217 for the first tie, 1 for the widened nested add, a nonzero binary64 underflow residual, and a finite binary64 overflow result.
- [x] `wang test tests/checked-binary32-operations.test.wang --strict` and `--native --strict`: 2/2 each. Verified signed zero, subnormals, NaN observation, overflow, cancellation without fusion, stable genuine binary64 arithmetic, operand order and contextual literals. Existing checked binary32 cast and float remainder fixtures: 5/5 each in strict VM and native. No native unsupported cases.
- [x] `wang format tests/checked-binary32-operations.test.wang --check`, strict OpenSpec change/current capability validation, and staged diff check passed.

Fresh baseline COFF through the repository Windows runtime tool. No full gate, new compile-time evaluation, reduction API, or cross-platform claims.
