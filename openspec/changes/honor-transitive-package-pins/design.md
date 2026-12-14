## Context

`wang get` writes one version-1 application lock. A transitive library may independently carry a lock; get has no authority to write that file. Ordinary source loading is lazy and watch must use the same validated snapshot it records. A Git checkout is shared storage, not the persisted identity key.

## Goals / Non-Goals

Bind all consumers of a selected edge to the same commit, verify the graph before publication, and keep path-only graphs free of Git effects. Not a package registry, cache rollback, full import validation during get, concurrency protocol, durable identity relaxation or crash-safe file replacement.

## Decisions

1. Read each package's own lock at discovery, even a Git leaf's. Look up the exact declared name and origin in the application and the declaring package. A missing file or absent row contributes no pin; a malformed selected commit or ambiguous row is an error. Direct declarations have no independent second owner. A path override has no active Git edge.
2. Ordinary resolution honors either pin, demanding equality when both exist. Update may reconcile an old application **branch** pin with an already maintained library pin only when this transaction's exact fetched commit agrees with the library. Same-name tag movement is still refused. The existing exact-reference fetch and detached HEAD check remain mandatory. An unpinned get requires a real Git HEAD, not a guessed commit. Unpinned source loading still does not generate a lock.
3. Per-resolution checkout locations prevent a later edge from switching a checkout already consumed. Records are keyed by dependency name and exact origin, not by the directory. A diamond with one key has a single record. Distinct aliases on the same compatible checkout retain independent keys. Different declarations that cannot share a cache or a v1 key are refused rather than selected by traversal order.
4. Only after all visited manifests, independent locks and keys validate and the complete lock encodes does get call the existing root writer. No command edits a dependency's lock. Earlier fetches/checkouts may remain. Stable identity queries retain their existing independent, read-only provenance checks and do not borrow an application pin.

## Risks / Trade-offs

Rejecting old incomplete records is intentional. Align the declaring package first; use an explicit application update when the selected tip matches. Conflicting requirements need separate compatible dependency keys and checkouts or an agreed revision. A validation failure preserves the root lock, not cache bytes. The final filesystem write, interrupted writes, concurrent processes, connectivity and remote authentication are outside this gate.

## Migration

No format upgrade. Keep a known-good app lock and the corresponding installed commits. Restore the matching declarations and child locks before retrying ordinary offline resolution. Revert resolver and loader together if rolling back.
