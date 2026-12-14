# G01: validated source-watch lock baselines

Windows x64 MSVC, local checkout at `0c714601a2c088565fb3f96ca48c3800a1ca9d8c`. One focused test binary and filter, with experimental typed async unset. The build deadline was 180 seconds and the harness deadline 25 seconds; both builds and both harness processes were waited on and confirmed exited.

```pwsh
$env:WANG_P01_TYPED_ASYNC = $null
cargo test --offline --locked -j 2 -p wang-core --test parse_cache -- source_watch_lock_baseline_ --test-threads=1
openspec validate bind-watch-baselines-to-validated-locks --strict
```

Before the fix the four regressions using the original CLI snapshot call all failed (0/4, 9 filtered). With the CLI and tests using the matching session's snapshot call, the same assertions passed (4/4, 9 filtered).

- `source_watch_lock_baseline_initial_creation_replacement_and_repair`: the lock is created or replaced after load. The next sample detects the unsupported version, a retry returns E_PACKAGE_LOCK without looping, and a valid repair agrees with a cold build.
- `source_watch_lock_baseline_new_dependency_and_checker_rejection`: a newly reached path dependency changes lock bytes without changing file size or mtime. Successful and failed checker paths both retry, settle and agree with a cold check; declared-only dependencies are not observed.
- `source_watch_lock_baseline_does_not_acknowledge_a_restored_pre_poll_value`: A before load, B validated, A restored before snapshot. The next poll still forces checking.
- `source_watch_lock_baseline_uses_the_validated_windows_cache_root`: a temporary pre-populated cache uses the validated canonical Windows key and notices deletion before snapshot. No revision pin, Git invocation or remote is needed.

Tests drive the loader, source-watch session, snapshot and retry boundaries synchronously. No watcher, CLI process, full build gate or non-Windows target was run. The compiler reported three pre-existing dead-code warnings in reflection.rs.
