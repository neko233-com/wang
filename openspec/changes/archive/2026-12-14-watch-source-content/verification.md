# Verification: Windows x64 MSVC

- Baseline: the earlier stable Wang CLI has the same mtime-only polling code as this change's parent. A 36-byte dependency changed from returning 11 to returning 22, with the original LastWriteTimeUtc restored exactly. The watch process did not reload in five polls; a fresh CLI printed 22. Advancing only the timestamp caused the baseline watcher to print 22.
- Candidate: `cargo test --locked --offline -p wang-cli --test watch_source -- --nocapture` passed 2 tests. A metadata-only touch was silent; the same-size and same-mtime content edit rebuilt the dependency. Parsing reused the importer (`hits=1 misses=1 checked=true`), and the warm and cold processes both printed `value=22`.
- The second test changed startup and newly imported source after the compiler read it. Both remained visible as pending edits when compared with the checked baseline; an already observed manifest retains its pre-attempt fingerprint.
- Scoped strict OpenSpec validation passed. No archive-watch, persistent artifact, full workspace or other-platform run was performed.

Candidate Windows compiler SHA-256: BF53A9B9B2C0A43156940A491AB0A4778F79DC749DD3CBDB89FC6CD9DA3469EE
