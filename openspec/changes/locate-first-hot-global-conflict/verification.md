## Focused Windows x64 gate

Use the normal, non-experimental configuration, a bounded process Job and the local lockfile. The tests build all programs from their own in-memory sources, including the two-module conflicts and the archives passed through the linked public C exports.

```powershell
cargo test --locked --offline -j 2 -p wang-embed --test hot_migration_order
openspec validate locate-first-hot-global-conflict --type change --strict
openspec validate hot-reload-modules --type spec --strict
```

Expect the existing checked cold-initialization order, not the textual import list, to decide the first retained value conflict. For independent ready siblings the current scheduler selects the later-discovered one first: importing z then a selects a; reversing the imports selects z. Declarations within each module retain source order. The synthetic archive reports the full path deps/pkg0/a.wang. Check source identity and the exact candidate byte span, a one-line location at the in-memory safe point, and the path and rendered line/column copied during the embedding callback. Marked-schema failure must still precede migration, old counters must continue after rejection and a compatible retry must commit. This is not an OS watcher, a separately loaded DLL, a native executable swap or a cross-platform test.

## Windows x64 receipt, 2026-12-15

The focused test group above passed **4/4** on `371c8c156ac6e04af392b6ed3d0dfce5c0eb3526`, based on W40 `a6bea5a674610486540b6c0c422f4a75c1a9658c`. Dev/test debug info was disabled and optional Wang settings were unset. No other Cargo group ran.

| Targeted case | Observed result |
|---|---|
| `first_conflict_follows_checked_dependencies_then_declarations` | The first incompatible declaration matched the candidate source object, byte range and 3:7 position. Swapping the two imports changed the selected sibling; swapping declarations changed the selected field. |
| `marked_schema_still_precedes_global_conversion` | A schema downgrade was reported before the incompatible retained value. |
| `safe_point_rejection_is_one_line_and_preserves_state_and_policy` | The source and archive-notice slots each reported a single line with `a.wang:3:7`, without the initializer's text or a commit notice. The old program produced 248, then 249. A compatible retry produced 259 with one successful reload. |
| `linked_exports_locate_each_rejection_and_commit_a_compatible_retry` | Two failed reloads reported `deps/pkg0/a.wang:3:7` through the existing callback. Calls returned 248, 249, 250 and then 260 after a compatible update. The test linked the real C exports into the Rust integration executable; it did not load a separate DLL. |

The first run on `af18cd5df75a174e11873748f0de7b6a30dac042` (PID 74544, exit 101, 1/4) assumed textual import priority and a bare archive filename. Those expectations were incorrect. Only the test fixture and these reproduction notes changed before the passing run (PID 112520, exit 0); production code was identical. The results below identify the retained test images, not standalone Wang AOT executables.

| Retained artifact | SHA-256 |
|---|---|
| Initial test executable | `B409A92E9A581D65BE7607F787993453296F6801547441DC6C253C8EF2AC496B` |
| Initial stdout, 1,764 bytes | `9DF7F1679E8B58C3A82CDF454B5A0788BAC4B59FDC8540A8D9005AF3DF3B928B` |
| Passing test executable | `815379908FEF27540359DA20856746C9DDF3BEFE8C7368ABA4F4BCD2A3BB894D` |
| Passing stdout, 401 bytes | `B41C19BE6690B1F6EBE9510CC05036004D4677E8E0BA9C36FE9100386EF7363E` |
| Passing Cargo stderr, 1,332 bytes including compiler warnings | `C194C23CCEF8C3D1CDD2558B45BACD7690121E5ECD0FF951EB574C5B31ABAE27` |

Both Cargo roots were waited. Each still had one unidentified Job member eight seconds after root exit. Only the respective private Job was stopped and verified empty. Strict validation of the change (PID 104408) and the `hot-reload-modules` specification (PID 109376) returned 0. Including the two metadata commands, all six pre-enrolled Jobs were closed with zero active members. This is focused VM and embedding evidence, not a full hot-reload or old-generation reclamation certification.
