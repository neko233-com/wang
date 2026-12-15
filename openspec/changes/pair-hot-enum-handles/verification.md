# Focused verification plan

Pending at source handoff. Run only the new group:

- `cargo test --locked --offline -j 2 -p wang-core --lib hot_schema::handle::tests::`
- `openspec validate pair-hot-enum-handles --strict`
- `openspec validate hot-reload-modules --type spec --strict`

One in-memory VM transition retains the same checked owner after reversing
imports and reordering explicitly numbered members. The candidate specifies
Idle (3), but the preserved owners must still print Ready (7) twice. Weak
witnesses must identify both allocations and the expired observer without
keeping them alive. Three other tests compare checked declarations only:
a different owner reusing the same local key, changes to the whole member
mapping, and different outer handle kinds. These controls never submit a
mismatched graph to a VM.

Not a watcher, archive relocation, native backend, arbitrary payload or
cross-platform gate.
