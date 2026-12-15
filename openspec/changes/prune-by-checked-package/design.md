## Context

The source loader checks every declared import before producing a build. Package imports retain the declaring key and resolved target; local file aliases do not carry package authority. The native cache origin already fingerprints the checked owners, edges, policy and consumed configurations/locks.

## Goals / Non-Goals

Select one current source owner without granting access. Do not reconstruct package IDs from paths or names, alter hot state, infer persistent provenance, or discard other packages based on alias reachability.

## Decisions

- Pass exact CLI keys separately. Do not reinterpret manifest strings or lower-case the key. The incremental input pairs a checked origin and its own program; the cache additionally hashes a domain and the framed, ordered key set.
- Match checked package edges from real application files only. Require one resolved external entry. Select that checked package root's disk files, not virtual modules first loaded by that importer. Check containment, entry reachability, and crossing edges with multiplicity. Comparing only distinct targets would hide an ordinary file alias alongside a legitimate package edge.
- Use the resulting module IDs only within this compile. Existing retained-call, initialization, global-read and metadata checks remain in force. Keep other owners intact: a package may have observable initializers even without a remaining import.
- Report the effective exclusion reason, not a prediction about linker section removal. Compare full and selected windows images against checked source behavior, actual object bytes and PE bytes.

## Risks / Trade-offs

A deliberately mixed file/package import boundary fails rather than selecting a partly shared owner. Restore ordinary package imports or omit the selector. In-memory archives do not carry these disk owner proofs. This is not remote source authentication, an update protocol, or automatic transitive dead-code removal.
