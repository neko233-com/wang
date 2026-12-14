# Local evidence

Windows x64, MSVC Rust, offline Cargo, three jobs. Before this change, a native ToString on a checked buffer and its view emitted bare decimal handles (redacted); native interpolation rejected the same buffer, while the VM produced lowercase hex text.

| Check | Observed result |
|---|---|
| Offline Cargo workspace check and source CLI build, three jobs | Passed |
| Core `executable_text_plan`, `language`, `stdlib_policy` | 76 passed |
| `cargo test -p wang-cli --test cli_tools -j 3 --offline` | 43 passed |
| Strict Wang VM and Cranelift `checked-buffer-text`, `native_string_order`, `string_alias`, buffer conformance | 6,150 passed each, no failures or native unsupported |
| Formatting checks on nine relevant Wang sources | No changes |
| Three fresh `bin-aot` executables vs VM | Both exit 0, identical raw stdout, empty stderr, including non-UTF-8 bytes, view window, and literal interpolation |
| Manifest with Io, Bytes, ToString allowed and Crypto denied | Both format `b"78"`; explicit Crypto.HexEncode still rejected by `E_MODULE_DENIED` |
| `openspec validate --all --strict` | 135 passed, 0 failed |

No native runtime C objects or ABIs changed, and no claim for other OSes, mobile or remote CI.
