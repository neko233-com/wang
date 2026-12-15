# Focused acceptance plan

Pending a pinned candidate. Use default Windows x64 MSVC, the matching existing runtime objects and an isolated target. Run under pre-enrolled bounded Jobs, offline, both optional experiments and `WANG_AOT_CC` unset:

```powershell
cargo test --locked --offline -j 2 -p wang-aot --lib -- native_cache::tests::checked_package_cache_keys_are_exact_and_separate_from_stems --exact
cargo test --locked --offline -j 2 -p wang-cli --test package_pruning -- --nocapture --test-threads=1
openspec validate prune-by-checked-package --strict
openspec validate module-gating --type spec --strict
```

The cache test uses the existing private identity and compares only keys. The CLI fixture uses disposable local path packages and a private home. Each child enters its own Job before execution with a 20-second limit. Record the compiler and test images, the checked application output, the no-source cold archive and every materialized COFF / PE / retention manifest digest. Compare all five independent markers in actual objects and images. No user cache, live registry, remote repository, old application or other platform is part of this gate.
