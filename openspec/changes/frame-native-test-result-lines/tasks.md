## 1. Isolate terminal rows

- [x] 1.1 Reproduce the VM, native newline and partial-print cases with a pinned local CLI.
- [x] 1.2 Update the two `crates/wang-aot/src/runtime.c` test emitters and `crates/wang-cli/src/native_test.rs` presentation; document direct and CLI consumers in `docs/aot-cranelift.md`.
- [x] 1.3 Add strict parsing and presentation controls plus a bounded `native_first_failure` regression.
- [x] 1.4 Validate the spec and regenerate the tracked Win64 runtime baseline in the isolated tree.

## 2. Integrated acceptance

- [ ] 2.1 Run the filtered CLI and Windows integration checks in the combined build; check both partial progress and deliberate failure recovery. Do not infer hosted target validation.
