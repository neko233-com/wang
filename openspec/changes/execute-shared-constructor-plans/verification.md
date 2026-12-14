# Local evidence

Windows x64, MSVC Rust, offline Cargo with three jobs. The preceding revision `228324c` printed `1\n2\n3\n` in the VM and `2\n1\n3\n` natively when a class literal spelled the second field first. Native and VM already agreed for a standalone bool field initialization and mutation; no slot ABI change was included.

| Check | Observed result |
|---|---|
| Offline Cargo workspace check and source CLI build, three jobs | Passed |
| Core `executable_constructor_plan`, `value_struct`, `language`, `executable_match_plan` | 61 passed |
| `cargo test -p wang-cli --test cli_tools -j 3 --offline` | 43 passed |
| Wang strict VM and native `checked-constructors`, `value-struct`, `call-arguments`, `bool_slot`, structure conformance | 5,127 passed per backend, no failures or native unsupported |
| Formatting check | 9 Wang files checked, no changes |
| Fresh `bin-aot` fixture vs `wang run` | Exit 0, exact stdout `1\n2\n3\nchecked constructors: 2 scenarios\n`, empty stderr on both |
| Original reversed class fields after the fix | Exit 0, exactly `1\n2\n3\n`, empty stderr on both |
| `openspec validate --all --strict` | 134 passed, 0 failed |

Cranelift runtime ABI and value layout unchanged. No claim for other OSes, mobile, or remote CI.
