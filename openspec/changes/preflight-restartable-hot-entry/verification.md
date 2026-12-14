# C04 VM application entry verification

Foshan Windows x64 MSVC, detached from `32f3109`, 2026-12-15 (UTC+8). Reused an existing offline test cache. Compiled just the two integration targets together, then ran each matching harness serially under a separate deadline. Equivalent scoped commands:

```pwsh
cargo test --offline --locked -j 2 -p wang-core --test hot_entry_recovery -- hot_entry_ --test-threads=1
cargo test --offline --locked -j 2 -p wang-core --test f4_hot_publication -- source_policy_commits_with_program_and_rolls_back_on_initialization_failure --exact --test-threads=1
openspec validate preflight-restartable-hot-entry --strict
```

- New target: **4 passed**. One VM serves 11, 12, 13 and 14 through three rejected offers, then receives host arguments and returns the preserved counter at 24 on the one valid commit. Neither the discarded initializer nor the false success notice appears. A rejected narrowing cannot forbid the subsequent policy.
- In 32 additional publish/replace rounds the pending slot releases superseded projects, compatible state advances once per round, and weak project references expire after the old frame returns. The final installed project also expires on VM drop in the recovery case.
- A directly loaded and reloaded host library supports named calls without main. Cold VM execution rejects a non-array single argument.
- Existing policy and initialization rollback: **1 passed**, 4 unrelated cases filtered. Build emitted three pre-existing dead-code warnings in `reflection.rs`.
- Both test harnesses use the VM in-process; no CLI watcher, long-run heap profile, process-level service drill, full suite or cross-platform test is claimed. The build and two harness processes were all waited on and confirmed exited.
