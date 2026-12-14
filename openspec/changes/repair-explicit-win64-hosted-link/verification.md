# Verification

- Baseline explicit hosted MSVC link of ordinary hello exited 1 with unresolved synchronization/Winsock imports (including `syncrt_mutex_new` and `WSAStartup`). The default self-linked path remained working.
- `pwsh -NoProfile -File scripts/verify-windows-hosted-link.ps1 -Wang target/debug/wang.exe` passed on Windows x64: cold/warm hosted hello, sync object cache reuse, hosted fallible task output, and default self-linked hello/fallible task. Artifacts were checked as Cranelift `bin-aot` and for the expected route in the retention receipt. The fixtures use no plugins and compare stdout/stderr to the VM after normalizing line endings.
- `cargo test -p wang-cli --test fallible_task_parity --locked --offline`: 3 passed. No POSIX or cross-target link changes or claims.
