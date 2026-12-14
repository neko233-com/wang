# Foshan Windows verification

Base: `3fec236517630b87cdb56fbb6095c6b323edfa6a`, 2026-12-15 local.

## Baseline

An isolated one-file project used only `Math.Round(1.5)`. The default allowed Math and a named profile both allowed and denied Math. Against the same source and the same selected profile, the verified baseline CLI returned 1 / E_MODULE_DENIED from `check`, but 0 from `build --mode lib`, publishing both archive and pack metadata. Both commands exited within five seconds. The temporary project was removed; no archive was executed.

## Focused verification

```powershell
$env:WANG_P01_TYPED_ASYNC = $null
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline -j 2 -p wang-cli --bin wang -- library_profile_tests:: --test-threads=1 --nocapture
openspec validate preserve-library-build-profile --strict
```

Cargo compilation and the filtered harness were run separately with 180 s and 25 s deadlines, respectively. Both exited; 4 passed, 0 failed, 13 filtered. Each test calls the CLI command handlers in-process on an exclusive temporary project.

| Test | Observed |
| --- | --- |
| `deny_beats_default_grant_before_either_output` | The default check succeeds. The named check and build both report E_MODULE_DENIED and neither output exists. |
| `grant_replaces_default_allow_and_keeps_both_denials` | Math rejected by default succeeds when explicitly granted. Reading the archive shows only Math allowed, both Fs and Io denied, no selectable profile table, and a pack manifest beside it. |
| `unknown_profile_never_publishes_outputs` | Unknown name rejected before either output. |
| `each_build_snapshots_its_policy_even_with_unchanged_source` | Rebuilding the same entry and output under a different profile changes the baked policy. Returning to the default via `build-lib` reproduces the first archive byte for byte. |

The strict change validation and staged whitespace check passed. The compiler warned that the detached checkout lacked prebuilt Win64 log, sync and types runtime objects. This group does not link AOT products. No archive execution, native, cross-platform, workspace-wide or release validation was attempted.
