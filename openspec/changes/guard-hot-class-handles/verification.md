# Focused verification plan

Pending at source handoff. The isolated commands are:

- `cargo test --locked --offline -j 2 -p wang-core --lib hot_schema::class_handle::tests:: -- --test-threads=1`
- `openspec validate guard-hot-class-handles --strict`
- `openspec validate hot-reload-modules --type spec --strict`

One healthy model keeps its key while two unrelated imports change order.
The same candidate should print 99, 99, 0, 0 when loaded cold and 7, 7, 2, 0
after the compatible swap, one integer per line. Inspect outer ownership,
shared inner identity and both weak observers. The observer comes first in
the candidate, and no witness may keep an owner alive.

The other cases check declarations, stable IDs or standalone ownership
guards only. No incompatible candidate is submitted to a VM. These cases
do not prove arbitrary graph migration, host rollback, archive or AOT behavior.
