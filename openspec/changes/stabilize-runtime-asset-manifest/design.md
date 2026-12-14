## Context

The existing Windows self-linker resolves by first filename prefix. Directory iteration cannot determine precedence. Local builds generate four runtime objects; only the FS baseline is tracked.

## Goals / Non-Goals

- Identical discovered names produce identical generated Rust in every checkout.
- Missing runtime objects produce actionable diagnostics for Windows x64 MSVC builds, not a general build failure.
- No new backend, object writes, C compiler invocation or change to which symbols a program needs.

## Decisions

List standard runtime filenames first, in lexical order, then sort all other existing .obj and .o files lexically. This keeps an auxiliary file with the same prefix from displacing the intended Windows object. Include each file relative to CARGO_MANIFEST_DIR using a Rust-escaped basename. Treat a missing directory as empty, propagate other discovery errors, and do not silently alter non-UTF-8 object filenames.

## Risks / Trade-offs

Presence is not proof of ABI or object integrity. A warning does not make a partial set usable for arbitrary native programs. The existing linker remains authoritative. The warning refers only to the standard Windows x64 MSVC object set.
