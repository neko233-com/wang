# Local evidence

Windows x64, MSVC Rust, offline Cargo with three jobs. Before this change, the VM printed a list and a class value by content, while native ToString produced two decimal handles instead (not recorded).

| Check | Observed result |
|---|---|
| Offline Cargo workspace check and source CLI build | Passed |
| Core `executable_text_plan`, `language`, `stdlib_policy` | 76 passed |
| CLI `typed_native_text` and `cli_tools` | 44 passed; opaque class and erased dynamic input both reject without emitting a native/VM artifact |
| Wang strict VM and Cranelift `checked-sequence-text`, `checked-buffer-text`, text conformance | 2,052 passed each, no failures or native unsupported |
| Formatting check | Ten Wang files checked, no changes |
| Fresh `bin-aot` fixture against `wang run` | Same exit 0, exact stdout `[1, 2]\n[1, 2]\n[1, 2]\n`, empty stderr |
| `openspec validate --all --strict` | 136 passed, 0 failed |

No VM display behavior, runtime ABI, or cross-platform guarantees changed.
