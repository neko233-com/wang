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

The Rust tests use private fixtures; a separate production CLI run on
NEKO233 verified user-scoped DPAPI on source commit `49b9fea`. The dedicated
cache path was initially absent. Four independent invocations observed
cold code generation, a warm hit, real recompilation after corrupting one
byte of the test's own protected receipt, and a recovered hit. All four
rebuilt and ran fresh PE executables with identical COFF, binary and stdout
bytes (`11` then `22`, exit 0). No existing user cache was overwritten.
This is Windows x64 opt-in evidence, not a production release or a
cross-platform persistence claim.
