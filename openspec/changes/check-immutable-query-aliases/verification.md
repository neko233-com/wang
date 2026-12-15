# Focused verification plan

Pending local Windows verification:

- `cargo test --locked --offline -j 2 -p wang-core --test global_query_aliases`
  checks source in memory only. Require the exact initiating span and reader
  notes for all six methods, each sequence family and shadowed copies.
  Also check an already initialized dependency, discarded references,
  early exits, skipped or empty queries and mutable shadowing.
- `openspec validate check-immutable-query-aliases --strict`
- `openspec validate language-core --type spec --strict`

No rejected source is run. This gate does not demonstrate new VM or native
query support, or complete coverage of unresolved callback identities.
