## Why

A private Wang function that satisfies the strict scalar Result temporary-observer proof is usable by a direct Result.Try call. The already-resolved receiver syntax for the same function unnecessarily rejects the same temporary borrow.

## What Changes

- Follow at most the exact checked private implicit extension target with existing Result-only observer restrictions.
- Authenticate receiver slot zero and each operand; preserve cleanup of just the proven owning temporaries.
- Preserve annotation, arbitrary method, reader-hop, retention, and move restrictions.

## Impact

- Affected specs: language-core.
- Affected code: shared checked Result.Try temporary-borrow proof only.
