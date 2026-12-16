## Why

An ordinary ABI2 archive may declare a missing entry named like an embedded standard package. The generic linked-memory fallback can substitute that package and let a consumer replace its live VM with code that the archive did not supply.

## What Changes

Require ordinary ABI2 archive entry presence using the same normalized names already used for source loading. Refuse a missing entry without evaluating the candidate.

## Capabilities

### Modified Capabilities

- `wanglib-packaging`: require transported entry source even when its name matches an embedded package.

## Impact

No format, target-check ordering, generic linked-memory behavior, import fallback, or explicitly supplied entry collision-precedence change.
