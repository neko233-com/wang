## Verification on Windows x64 (NEKO233)

- `cargo check --workspace`: pass.
- `cargo test -p wang-aot --lib`: 44 pass. A real Cranelift COFF is
  identical on cold and warm paths, the warm path never invokes code
  generation, and a new executable is linked after deleting both old
  outputs. The rebuilt executable prints the expected bytes.
- `cargo test -p wang-core --test parse_cache --test package_contracts --test stdlib_policy`:
  84 pass. The persistent test suite also covers a valid imported signature
  change and a rejected interface break; same-size/same-stamp source edits,
  profile, permission, lock, pruning, ISA, optimization and image changes;
  corrupt, wrong-key, foreign, invalid-COFF and uncommitted receipts.
- Source-built CLI: help includes `--incremental`; VM/plugin requests
  reject it before constructing a cache; an ordinary no-plugin interface
  dispatch build produces the same output as the VM.
- `openspec validate --all --strict`: 174 pass.

The AOT cache tests use private filesystem fixtures and a test-only
authenticated protector, not a production CLI override. The Windows DPAPI
guard is compiled and the actual running-image hash was verified read-only.
A live DPAPI cold/warm CLI smoke needs an isolated Windows user profile;
the owner's production cache and credentials were not changed. This is
not a stable release gate or a cross-platform persistence claim.
