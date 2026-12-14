## Context

The old update fetched all tags, then detached a short local name or HEAD. The local name need not move after a fetch. The lock collector separately queried HEAD and ignored lookup errors.

## Goals / Non-Goals

One direct Git dependency, sequential use of its cache. No cache mutex, transaction across packages, lock-file write atomicity, new manifest field, or changes to ordinary get and path resolution.

## Decisions

- Keep path precedence. Select tag, then branch, else remote HEAD. Validate the fully qualified name with Git before resolving the cache. Use separate arguments, not a revision expression supplied by the caller.
- Both fresh and warm caches fetch the one requested source from origin with no implicit tags, no configured refmap and an overwritten FETCH_HEAD. Read it only after successful fetch. Peel to a full SHA-1 or SHA-256 commit; never query a local branch as a fallback. Another concurrent writer to that cache remains unsupported.
- Compare the peeled commit of an unchanged tag declaration to its existing selected pin before checkout. The v1 lock stores a branch and tag under the same field: switching to a tag of the same name cannot silently move that pin either. Changing to a different declared tag is the explicit migration.
- Detach by full OID and verify actual HEAD. Propagate the verified value, not an optional re-read. Resolution errors return through resolve_all_inner before resolve_all encodes and writes the lock. Created cache directories or downloaded objects can remain; this is not rollback of arbitrary Git state.

## Risks / Trade-offs

The focused test uses a single private local origin, no public service. It covers neither transport authentication nor interrupted disk writes. A missing ref or moved tag now fails instead of silently using the wrong source. A caller must select a different tag or restore the old one at its source.
