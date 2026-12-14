# Local evidence

Windows x64, MSVC Rust, offline Cargo with three jobs. On the preceding revision `b05a2d9` the VM mislabeled a typed list literal as an array; native emitted empty type names for concrete array/list constructors.

| Check | Observed result |
|---|---|
| Offline Cargo workspace check and CLI build | Passed |
| Core `executable_sequence_plan`, `language`, `stdlib_policy`, `hot_transactions` | 83 passed, including VM alias mutation without a copy |
| `cargo test -p wang-cli --test cli_tools -j 3 --offline` | 43 passed |
| Strict VM and native `checked-sequences`, `checked-sequence-text`, collection and buffer conformance | 7,684 passed per backend, no failures or native unsupported |
| Formatting checks | 15 Wang files, no changes |
| Fresh `bin-aot` vs VM on concrete sequence labels | Both exit 0, exact stdout `array\nlist\nlist\n`, empty stderr |
| Fresh `bin-aot` vs VM on invalid indexed view | Both exit 1, exactly `base\nindex\n`; both diagnose an out-of-bounds access |
| `openspec validate --all --strict` | 137 passed, 0 failed |

Readonly/erased native type labels, ownership proofs, native ABI and other OS evidence are outside this change.
