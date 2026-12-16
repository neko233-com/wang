## Why

A cold call through a permanently initialized readonly interface field has one checked nominal target. The initializer dependency scan currently sees the holder read but omits that method's own readiness dependencies.

## What Changes

- Prove one exact readonly interface field from a direct immutable non-hot global constructor.
- Preserve all normal operand reads, ordinary interface dispatch, and existing restrictions on aliases and mutable or opaque origins.

## Impact

- Affected specs: language-core.
- Affected code: cold initialization receiver dependency proof only.
