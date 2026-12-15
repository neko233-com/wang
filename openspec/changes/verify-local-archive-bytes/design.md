## Context

The normal compiler already knows the selected entry, transport names, package edges, policy and source bytes. Regular dependency resolution may fetch or change a Git checkout. A source tree with only path packages need not have stable symbol identities.

## Goals / Non-Goals

Reproduce ordinary archive bytes in memory, not the lifecycle or a provenance envelope. Do not admit or install code. No signing, consistent multi-file snapshot, verification of side reports, or promise that an arbitrary filesystem path is local storage.

## Decisions

1. Explicit source and requested target, never candidate-provided paths. Use the existing loader with a local-only guard on each selected external import before dependency resolution. Keep lock checks, profile validation and the ordinary checker. Unsupported Git edges mean unverified even with a warm cache.
2. Use the ordinary header builder and byte encoder without changing output ordering. Report input digests sorted by transport name separately. Never hash a reserialized candidate or treat an embedded declaration as evidence.
3. Compare one opened regular candidate file in chunks, including EOF and any trailing data. Finish the SHA-256 even on mismatch. Initial length bounds the stream plus one byte; an observed length race is an error. The caller must keep inputs stable; concurrent same-length writes are not excluded.
4. Exit 0 for equality, 1 for different bytes and 2 for an incomplete comparison. The JSON protocol separates unavailable evidence from a genuine mismatch. Raw source texts are not copied into the input list.

## Risks / Trade-offs

Holding the reference bytes costs memory proportional to a normal source archive. Exact compression-free wire equality includes metadata and the producer version. It deliberately rejects even a semantics-preserving reformat as a byte mismatch. The ordinary wire format cannot attest repository identity or every field of a local lock.
