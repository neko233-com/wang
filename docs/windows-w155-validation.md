# W155: tiny client archives, publisher signatures, and 64-bit shard reads

This is scoped Foshan Windows x64 evidence. It does not sign off any platform.

- The ordinary unsigned client baseline uses three authored Wang files (414 bytes total). The C Embed ABI cold-loads A, hot-replaces only B's logic module, keeps A's live state rather than reseeding it, and preserves B's code/state when an unsupported archive target is refused. A wrong module path does not mutate output or client state. This baseline is not a protected-package test.
- Native Rust builds can opt into the `publisher-archives` verifier for bounded ordinary snapshots. Pinned Ed25519 checks exact bytes against a caller-provisioned key and product/channel/target; tests distinguish tampering and a correctly signed wrong audience. This verifier is not wired into a loader. No encryption, obfuscation, durable rollback policy, or protected first package or hot update is certified.
- The independent project shard reader checks 64-bit logical ranges with a bounded caller buffer. Its in-memory source distinguishes sentinels at 32 bytes, 4 GiB + 32 bytes and 2 TiB + 32 bytes, and covers a cross-shard read, truncation and overflow. No large or sparse test file was created. This is not an end-to-end project-capacity claim.
- The local Windows fixture helper passed actual normal/over-cap/exception checks at an 8 MiB maximum. It closes only test-owned scratch files and leaves an unrelated incumbent untouched. The test runner left no active process or scratch files.

Seven Rust checks passed across three common-start jobs with 47.55 ms of measured common process lifetime. They exited normally with both streams closed and no active processes; their empty scratch directories were removed. The selected build reused one warm cache.

No full regression or GitHub Actions run was used.