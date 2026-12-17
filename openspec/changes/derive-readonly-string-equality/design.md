## Context

Builtin derivation adds an ordinary method before expression renumbering and normal checking. Native string equality already uses explicit lengths and byte comparison.

## Goals / Non-Goals

- Allow a built-in immutable string in a readonly constructor-initialized field for `@Equals` only.
- No new dialect, runtime function, string normalization, general container/reference equality, generated formatting, or VM/archive/client hot-update route.

## Decisions

Use a kind-specific source-field allowlist. Keep the existing handwritten exact-signature branch before any generated-field validation. Reuse ordinary field reads, boolean composition, and checked string equality; do not allocate or introduce runtime permission requirements for the equality itself.

## Risks / Trade-offs

Readonly field declarations are an opt-in boundary. A readonly slot of optional or mutable shared data is not a string and remains unsupported. Existing class `==` remains unchanged.
