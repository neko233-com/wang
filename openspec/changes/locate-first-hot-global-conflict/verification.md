## Focused Windows x64 gate

Use the normal, non-experimental configuration, a bounded process Job and the local lockfile. The tests build all programs from their own in-memory sources, including the two-module conflicts and the archives passed through the linked public C exports.

```powershell
cargo test --locked --offline -j 2 -p wang-embed --test hot_migration_order
openspec validate locate-first-hot-global-conflict --type change --strict
openspec validate hot-reload-modules --type spec --strict
```

Expect the checked import and declaration order to decide the first retained value conflict, including when conflicting modules share a global name. Check source identity and the exact candidate byte span, a one-line location at the in-memory safe point, and the path and rendered line/column copied during the embedding callback. Marked-schema failure must still precede migration, old counters must continue after rejection and a compatible retry must commit. This is not an OS watcher, a separately loaded DLL, a native executable swap or a cross-platform test.
