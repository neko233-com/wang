## Why

A direct predicate and a local copy of it can read the same not-yet-ready
global. Only the direct form currently contributes an initialization edge.

## What Changes

- Follow immutable local copies of a checked function reference at an existing
  synchronous query site. Continue to ignore a reference that is never invoked.
- Preserve lexical shadowing, reachability, the initiating diagnostic span
  and the existing reader and declaration notes.

## Capabilities

### Modified Capabilities

- `language-core`: global readiness through immutable local query callbacks.

## Impact

A newly rejected forward read can be fixed by declaring the required value
earlier or moving the query to the entry function. No query syntax, editor
grammar, ABI, archive format or backend support is added.
