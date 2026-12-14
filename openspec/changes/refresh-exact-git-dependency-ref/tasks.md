- [x] Implement direct Git update selection, commit verification and moved-tag rejection.
- [x] Document the lock and cache boundary, and add a Windows file-only integration fixture with a real Wang consumer.
- [x] On Foshan, under a bounded job created before process entry, run `cargo test --locked --offline -j 2 -p wang-cli --test git_update_ref -- --test-threads=1` with native Git first on PATH. Check exact warm/cold commits, prior offline pin, source result, tag peeling and byte-identical locks after rejection.
- [x] Validate the scoped change and package-registry-git specification with OpenSpec strict mode.

[Evidence and the first outer supervisor failure](verification.md).
