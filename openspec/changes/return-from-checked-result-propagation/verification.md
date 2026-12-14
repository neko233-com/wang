# Verification

- NEKO233 Windows x64 only. `cargo test --locked --offline -j 3 -p wang-core --test f2_result_try`: 6 passed; existing local binding and compatibility, direct return IR graph with two terminal successors, exact Err and normal lossless Ok widening, and checked rejection of other positions/task boundaries.
- `cargo build --locked --offline -j 3 -p wang-cli` succeeded. The focused `tests/f2-result-try-return.test.wang` passed `wang format --check` and ran with identical stdout/exit in source VM and one genuine default Windows Cranelift MZ PE (`wang build-bin ... --no-plugins`). Both source test cases execute inside the program entry.
- Covers signed int8 minimum widened correctly to int32, unsigned byte widened to uint32, boolean false, equal numerical zero in opposite tags, Err discriminator repacking from bit 16 to bit 32, ordered once-only input arguments, unreachable trailing code and nested Arc cleanup on both arms.
- Strict OpenSpec and Git whitespace checks passed. No archive rerun, native runtime C, automatic fallback, host ABI, cross-platform work, or full regression run.
