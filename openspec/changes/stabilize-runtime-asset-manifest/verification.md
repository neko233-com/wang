# Focused verification: runtime object catalog

Base: `5b7e7da874339edcfa04708467669c1f8cd80a10`, isolated Foshan Windows x64 MSVC checkout, with only the tracked FS object in the asset directory.

- `rustc --edition 2021 --test crates/wang-aot/tests/asset_manifest.rs -o target/asset-repro-check/asset-manifest-tests.exe`, then run that executable with `--test-threads=1`: **4 passed, 0 failed, 0 ignored**. The cases cover canonical selection, reversed creation order across two distinct roots, non-object entries, Rust literal escaping, missing versus invalid directories, and partial versus complete object sets.
- Compiled `crates/wang-aot/build.rs` directly with `rustc --edition 2021`, set `CARGO_MANIFEST_DIR` to the crate directory, `OUT_DIR` to the dedicated output directory and `TARGET=x86_64-pc-windows-msvc`. The generator exited successfully and warned that log, sync and types are missing. It suggested the local runtime rebuild and CLI rebuild.
- Compiled a Rust smoke executable including the generated table under those same environment variables. The table contained one entry named `runtime-fs-x64-windows.obj`; its 142,568 bytes matched the tracked file byte-for-byte. No runtime object was rebuilt or added by this check.
- OpenSpec 2.4.1: `openspec validate stabilize-runtime-asset-manifest --strict` passed. Test and smoke executables had individual deadlines of 15 and 10 seconds; no timeout or process termination was needed.

This is a generator check, not a full Wang build, native linker or CPU/OS conformance claim. Native developers still need to run `pwsh -NoProfile -File scripts/build-aot-runtime.ps1` before rebuilding the CLI for the complete Windows runtime.
