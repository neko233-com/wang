## Context

Ordinary source loading already validates the application and importer locks
as separate snapshots. Stable identity instead discards validated lock data
and reopens the importer's file while following its edge. It confirms the
installed origin, HEAD, clean worktree and exact Git bytes, but the application
may independently select another commit.

## Decision

Retain the validated lock or confirmed absence per canonical package root
for all loader modes. Direct imports keep the application itself as declaring
owner. Every deeper Git edge still requires its immediate declaring lock,
including a reference matching that manifest. When the application includes a
row for that exact declared dependency name and raw Git origin, require
one full lowercase commit equal to the declaring pin. Do not normalize
origins for lock selection, compare display names, or introduce an application
tag check: a reference on the selected declaring row remains authoritative.
Reuse ordinary selection for the optional row without entering ordinary
checkout, repair or fetch paths. Check before canonicalizing the leaf cache.
Malformed selected rows and conflicts use the existing import diagnostic;
neither the origin text nor private paths are part of the new message.

## Scope and trade-offs

This adds a rejection to durable queries, not a requirement that applications
duplicate every transitive pin. To recover, reconcile the relevant application
and declaring pins against the intended installed commit, then query again.
Rolling back this change reverts only this cross-check; no package re-encoding
or lock migration is needed. The shared snapshot is not an atomic snapshot of
multiple files. No claim about remote ownership, signatures, publication,
concurrent writers, ordinary path dependencies acquiring a locked identity,
or Git input to `verify-lib`.
