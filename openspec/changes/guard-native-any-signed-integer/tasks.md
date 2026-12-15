## 1. Source

- [x] 1.1 Record actual local signed literals and direct aliases of the same SSA definition. Invalidate on stores without consulting runtime memory.
- [x] 1.2 Check signed provenance and the explicit target range independently of widening. Preserve existing typed casts.
- [x] 1.3 Add a healthy consumer and compile-only proof controls, and document the supported subset.

## 2. Focused Windows verification

- [x] 2.1 Run only the three `native_any_signed_` AOT library tests. Rejected sources stop at compilation; never execute them.
- [x] 2.2 Compare `tests/fixtures/native-any-signed.wang` in source VM, source-absent ABI 2 VM and independent default Win64 PE to the same exact stdout: `42\n-128\n127\n32767\n2147483647\n9223372036854775807\n1\n`.
- [x] 2.3 Validate `guard-native-any-signed-integer` in strict mode.

See [verification.md](verification.md) for the measured scope and artifact hashes.
