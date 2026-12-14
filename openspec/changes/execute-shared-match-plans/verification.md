# Local evidence

Windows x64, MSVC Rust, offline Cargo with three jobs. On the preceding revision `69277e8`, contextual float match with arms `true => 3, false => 4.5` printed 3.0 and 4.5 in the VM, but native rejected an `fcvt_from_sint` operand already of type f64.

| Check | Observed result |
|---|---|
| Offline Cargo workspace check and CLI build, three jobs | Passed |
| Core `executable_match_plan`, `executable_call_plan`, `numeric_failure_edges`, `language` | 61 passed |
| `cargo test -p wang-cli --test cli_tools -j 3 --offline` | 43 passed, including match reachability and native retention |
| VM and native strict `checked-match`, `match-expressions`, `tests/conformance/patterns` | 5,124 passed per backend; no failures or native unsupported |
| `wang format … --check` on those 7 Wang test files | No changes |
| Fresh `bin-aot` fixture compared to `wang run` | Both exit 0, exact stdout `checked match: 2 scenarios\n`, empty stderr |
| Original contextual-float reproduction after the fix | Both exit 0, exact stdout `3.0\n4.5\n`, empty stderr |
| `openspec validate --all --strict` | 133 passed, 0 failed |

No mobile, other-OS, or remote-CI validation is asserted.
