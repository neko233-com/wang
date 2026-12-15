# Focused verification plan

These are planned checks, not results. Use a reviewed Windows x64 checkout and bounded owned Jobs. Require both output streams drained and no surviving members.

1. Run `cargo test --locked --offline -j2 -p wang-core --test f2_weak_return_temporaries -- --nocapture --test-threads=1`. Expect three checked IR cases: fresh operand positions, legal but unproved call shapes, and exact receiver and return metadata for both arms. Metadata variations must never be executed.
2. Use one default CLI from the reviewed source. Copy `tests/f2-weak-return-temporaries.test.wang` only as `main.wang` in a fresh directory. Run the source, build a library, build a self-linked executable, run the ABI2 library from a separate directory without loose source, then run the Windows x64 executable. Keep the caches independent.
3. Expect each execution to exit zero and print `direct Weak cleanup passed` followed by one LF (27 bytes); allow only the usual archive banner on cold stderr. Internal assertions cover zero counts and None for both sole temporary owners, the earlier clone's lifetime, both branch results, restoration of named owners, live upgrades to ±4000000000 and expiry after scope exit.
4. Run `openspec validate release-weak-observer-temporaries --strict --no-interactive` and `openspec validate ownership-memory --type spec --strict --no-interactive` only.

This group does not cover fault or cancellation routes, dynamic dispatch, byte reclamation or full-platform acceptance.
