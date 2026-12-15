# Focused verification plan (not run)

On Windows x64 MSVC, use one scoped crate gate:
`cargo test --locked --offline -j2 -p wang-core --lib interp::ordinary_ownership_tests::deadline_local:: -- --test-threads=1`.

Expected: exactly three tests. Two independently check ABI 2 reproof and the old inline form, and check five unsupported sources with no execution. The third observes the real owned timer's registered waiter and nonterminal state, an independently queued Wang companion on the one physical worker, then ordinary root close with its first diagnostic, no resumed tail, retired frame and timer, released capture and independent timer unchanged. A time limit guards the observation; it is not retirement evidence.

Use only `crates/wang-core/tests/fixtures/deadline_start_local.wang.txt` as the portability source. On future authorization, copy it byte-for-byte to `main.wang` for source VM, pack and launch in a source-free ABI 2 directory, and build then execute the default self-linked Win64 PE. Each healthy invocation must exit zero and emit exactly `37\ndeadline range preserved\n` (28 bytes, LF), including an actual dynamic 60001 duration with existing Failed aggregation and no success marker. No hosted/native ABI, generic wait, timer-capacity or performance claim is implied, and no rejected sample is a runtime test.
