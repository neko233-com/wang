# Windows source-watch UTF-8 recovery

Base: `5a1b9051821fb95947468a16170a0a5cac972933`, Windows x64 MSVC, stable Rust 1.100.1, offline debug build with `CARGO_PROFILE_TEST_DEBUG=0`, two Cargo jobs. This is a focused source-watch group only.

On the base CLI (`8DF857AF6BB6716C8D9D2293780160C287FA11263D4AD9D54EDDD7C009B5A6C3`), the two new reproductions failed: the live process timed out waiting for any rebuild after the dependency-only repair, and a repair between rejection and snapshot was invisible on the next poll.

After the fix (`16F9CB00DBD97B7C4B4D7406CCFD6CC8D1251A45D898DF1F2611D6C596A35A43`):

- `cargo test --locked --offline -p wang-cli --test watch_source -- --nocapture`: 12 passed, 0 failed or ignored.
- PID 130844: `value=11`, missing sibling, invalid UTF-8, no retry loop, then a same-size and same-mtime repair to that sibling alone. The importer did not change. The checked retry had one parse hit, one miss, one check and output `value=22`, matching a new cold process.
- Saving a corrected source after the failed read but before snapshot creation was observed at the next poll. The watch rejection and one-shot rejection matched. A failed read inside a separate package did not create a root-package retry edge.
- `openspec validate recover-invalid-utf8-watch-import --strict` passed with OpenSpec 2.4.1. This evidence does not cover other targets, archive watch, arbitrary filesystem failures, or whole-project latency.
