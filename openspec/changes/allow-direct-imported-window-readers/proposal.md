## Why

A byte-window reader can live beside the schema that it reads without exposing a mutable view or duplicating parsers in caller modules.

## What Changes

- Accept a direct `alias.reader` that names a public, ordinary synchronous Wang function in a checked import.
- Bind the exact imported module and apply the existing read-only and local-owner proofs unchanged.

## Capabilities

### Modified Capabilities

- `language-core`: checked scoped byte windows may select a direct public reader through a resolved import.

## Impact

Private checker resolution and tests/documentation only. No new syntax, mutation, indirect callback, foreign calls, container or runtime ABI.
