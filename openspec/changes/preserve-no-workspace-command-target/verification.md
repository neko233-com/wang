# Foshan Windows verification

Base `685512ce5fc70a4d9619979c8fa3ae80859a5374`. The pre-fix CLI matched the Windows receipt for `251c62806859e8dd24298e21659d65517733e7cc` before the plan update. Its SHA-256 was unchanged after the focused tests.

## Baseline

In an isolated directory with a valid package default entry, a different source containing a bool/integer type mismatch, and a test-only subdirectory, no workspace file:

| Command | Baseline |
| --- | --- |
| `wang check broken.wang` | Exit 1, type mismatch on the selected file. |
| `wang check broken.wang --all` | Exit 0, checked the wrong entry. |
| `wang build broken.wang --all --mode lib -o probe.wanglib` | Exit 0, published an archive despite the selected file's error. |
| `wang test unit --list-groups --all` | Exit 1, incorrectly required a package at the test subtree. |

All four bounded CLI calls exited. No generated archive ran. The temporary fixture was removed.

## After

```powershell
$env:WANG_P01_TYPED_ASYNC = $null
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline -j 2 -p wang-cli --bin wang -- workspace_target_tests:: --test-threads=1 --nocapture
openspec validate preserve-no-workspace-command-target --strict
```

The Cargo compilation and filtered CLI harness ran separately with 180 s and 25 s deadlines. Both exited normally. **5 passed, 0 failed, 20 filtered**. The four baseline and two verification process handles were waited on and no owned fixture directories remained.

- An invalid explicitly selected file fails even with a valid default entry. A valid selected file succeeds even if the default is invalid.
- A bad file publishes no archive or pack metadata. A good file produces byte-identical archives with and without the flag, both naming the selected file.
- The named file and its test-only parent both list the local group and exclude a sibling outside that subtree.
- With an actual workspace, all three command handlers use the enrolled member instead. An empty workspace does not become a single-file invocation.
- A malformed workspace still fails when requested and is ignored by ordinary commands.

The group exercised the command handlers in-process, listed groups and inspected archive metadata without executing Wang code. No native product was linked; the warning about missing prebuilt Win64 runtime objects in the isolated tree concerns native linking only. No broader or cross-platform suite was run.
