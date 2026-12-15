## Why

A fully checked immediate class constructor passed to an interface formal
already fixes that invocation's receiver. The ordinary cold scanner currently
recognizes immutable global operands but not the immediate constructor. If
the independent closed-prefix proof has ended, a reachable method read of a
later required global can be missed.

## What Changes

Use the constructor's checked nominal identity for one direct synchronous
call with a fresh scalar-literal operand. Feed it into the existing
per-invocation cold readiness check, not runtime dispatch.

## Impact

- Affected spec: `language-core`.
- Affected code: the cold initializer scanner only.
- No ABI, runtime, hot reload, or general dynamic-dispatch change.
