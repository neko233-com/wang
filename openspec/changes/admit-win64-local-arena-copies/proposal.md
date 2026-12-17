## Why

The checked source and ABI2 VM preserve direct same-type lexical Arena
owners. Win64 AOT still rejects a healthy immutable owner alias, even
where the owner's origin and complete local lifetime are known. Add
that ordinary native subset without enlarging the existing ArenaRef,
assignment, call or return surface.

## What changes

Retain one native frame owner for an immutable, resolved local copy
rooted in Arena.Begin; use the standard lexical cleanup at every normal
scope or loop transfer. Owners share End and slot backing. A separate
bounded allocator assay distinguishes release of one owner from release
of the backing and dead descriptor. No other target, runtime dependency,
public ABI, GC or native worker route is enabled.
