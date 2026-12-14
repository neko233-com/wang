# Focused Windows VM verification

Base: `5a1b9051821fb95947468a16170a0a5cac972933`, isolated worktree, Windows x64
MSVC, repository stable Rust, locked dependencies. Run from the Wang root:

```powershell
cargo test --locked --offline -j2 -p wang-core --lib scheduler::resume_tests:: -- --skip private_local_io_completes_and_cancels_real_held_tasks_without_a_worker_lease
```

Exit 0: 11 passed, 0 failed, 1 ignored (ordinary task lifecycle needs its
separate process watchdog), 89 filtered out (including the unrelated held-I/O
fixture). The new VM test checks eight combinations across the two registration
orders: three terminal outcomes and an ancestor cycle. An uncompleted child
prevents wakeup; cancellation plus failure produces Failed. The actual queued
item is re-enqueued unchanged, consumed by the Wang worker and verified as a
Join boolean. Existing dormant, ready and after-delivery cancellation coverage
remains in the focused group. The three reflection dead-code warnings were
already present in the baseline build.

No full suite, AOT, cross-platform or long-running tests. No public typed
ordinary async claim. A future direct `await task` consumer needs its own
checked IR operation and payload ownership; it must not reinterpret this
boolean Join expression or bypass terminal publication.
