## Context

Packed POD locals are fixed arrays; ordinary dynamic lists use wider slots. Neither implementation should be silently replaced. A dense list needs a compact element representation, a stable alias identity and a checked route for resizing without exposing a borrowed byte address.

## Goals / Non-Goals

- Admit binary32 in one explicit local form with exact width, bounds, observable capacity and normal-return cleanup.
- Do not expose backing bytes, change arbitrary List or permit reflection, host transfer, cross-frame ownership or new automatic boxing.

## Decisions

Use the existing generic type spelling on an outer let. Restrict new/alias sites to checked synchronous free functions. Bind a private owner per invocation, never by a public handle. Alias bindings share the owner's declaration. Calls use checked receiver identities and operations, not textual guesses. Require List and Bytes, recheck archived source, and refuse unproved uses. Reject unsupported scopes rather than inventing a public ABI.

One private byte allocation contains a four-byte count and capacity times four bytes for little-endian binary32 values; numeric conversions follow the existing Math boundary. Only a proved private descriptor may grow. Evaluate operands, convert values, and validate the entire intended range before a possible reservation. On failed growth publish nothing. On success reload the current data, write the element and then its count, with no callback or fallible call between. Previous scalar copies remain values.

## Risks / Trade-offs

A growth event copies the old allocation. Native free-list accounting is not an OS memory promise. Reject aliases that might outlive the owner. A future dynamic-array boxing policy needs its own decision, including inferred mixed arrays and implicit assignment to any. This change does not redefine those rules.

## Migration Plan

Existing code requires no changes. Opt in where the bounded local API is sufficient. Removing the feature requires changing those new call sites back to ordinary storage. No layout is exported or persisted.
