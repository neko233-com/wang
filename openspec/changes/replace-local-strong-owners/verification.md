# Focused verification plan

Pending Windows x64 checks only. Use bounded owned process groups, capture both output streams and require zero remaining members.

1. With the default MSVC backend and no Hosted override, run `cargo test --locked --offline -j2 -p wang-aot --lib local_strong::tests:: -- --nocapture --test-threads=1`. Expect three cases: exact binding counts across regions, static non-admission of unproved stores, and Clone before old release followed by current-slot then peer cleanup in CLIF. Do not execute the excluded programs.
2. Copy only `tests/f2-local-strong-replacement.test.wang` as `main.wang` in a new directory. Use the reviewed default CLI to run it, pack it, link it with plugins disabled, consume the ABI2 library in a separate directory without loose source or shared cache, then run the resulting Windows x64 executable.
3. All three executions must exit zero and print `local strong replacement passed` and LF (32 bytes). Only the standard archive banner is expected on cold stderr. The sample checks weak expiration, old payload reads, clone sharing, early return, continue, break, normal scope exit and last-owner expiry with failed Upgrade returning None.
4. Run only `openspec validate replace-local-strong-owners --strict --no-interactive` and `openspec validate ownership-memory --type spec --strict --no-interactive`.

No memory-byte counts, other targets, abrupt exits, arbitrary stores or whole-family closure are claimed.
