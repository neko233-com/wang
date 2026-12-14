## 1. Semantics and implementation

- [x] 1.1 Check both builtins, bit observation and default Win64 dispatch; scope the new requirement and document the change.
- [x] 1.2 Align the VM and standalone Win64 scalar pair operations without changing ordered comparisons or SIMD.
- [x] 1.3 Add a bounded Win64 CLI test with integer-bit oracle and fixed Wang matrix plus range folds.

## 2. Focused verification

- [x] 2.1 Build only the Win64 types object with `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly`. Check the six input marker and the unchanged sibling objects.
- [x] 2.2 Run `cargo test --locked --offline -j 2 -p wang-cli --test math_extrema -- --nocapture --test-threads=1` for source, source-absent archive and default self-linked Windows x64 PE. Record exact outputs and bounded process cleanup.
- [x] 2.3 Run `openspec validate align-binary64-extrema --strict` and `openspec validate language-core --type spec --strict`. Record scope and limits.

[Scoped Windows receipt](verification.md) records the two outer-Job cleanup exceptions and the first strict warning separately from the functional result.
