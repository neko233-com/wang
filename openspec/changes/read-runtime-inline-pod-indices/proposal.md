## Why

Existing inline POD fields have a useful fixed stride and preserve nominal element values, but only literal projections work. A game-side loop cannot read coordinates, IDs or a fixed value table by a checked local lane without branching manually at each call site.

## Scope

Add exact int32 runtime read indices to existing 1–4 element inline POD fields, reusing the checked layout and current packed value-array bounds failure. Preserve literal diagnostics, nominal element identity, by-value snapshots, fixed extent, and declaration layout. No new type syntax, writes, boxed container, view, raw pointer, ABI or runtime C changes. The Windows consumer will be tested against independent finite known values.
