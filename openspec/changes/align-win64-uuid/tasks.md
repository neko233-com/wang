## 1. Windows runtime and public scope

- [x] 1.1 Align R1-uuid and the bilingual user notes without changing signatures or promising cryptographic, unique or monotonic IDs.
- [x] 1.2 Use fresh system bytes with balanced loader lifetime; encode v7 milliseconds before the existing masks.

## 2. Focused evidence

- [x] 2.1 Add the source/cold/PE case, current-artifact guards and an independent format, variation and time oracle.
- [ ] 2.2 In an isolated Windows x64 tree regenerate only types: `pwsh -NoProfile -File ./scripts/build-aot-runtime.ps1 -TypesOnly`. Check all six inputs and the matching COFF marker; retain known matching FS, sync and log.
- [ ] 2.3 Use one owned local job and the default production configuration for `cargo test --locked --offline -j 2 -p wang-cli --test uuid_windows -- --nocapture --test-threads=1`. Save CLI, ABI 2 archive, PE and per-mode output digests, counts and process cleanup.
- [ ] 2.4 Check `openspec validate align-win64-uuid --strict`, `openspec validate stdlib-platform --type spec --strict` and record the exact verified scope, including untested failure injection and other targets.
