## Why

A global can infer its type from a named function. Before initialization its VM slot has no callable default. Checking function bodies after type inference identifies the slot, but a synchronous helper reached by an earlier initializer can currently read it too early.

## What Changes

- **BREAKING**: reject a cold read of an unready function-valued global, even for a plain copy or a query on a known empty sequence. Move the binding before the dependent initializer or defer the read.
- Preserve ordinary reachability, name resolution and direct inference diagnostics. Do not infer new callback edges.

## Capabilities

### Modified Capabilities
- `language-core`: cold readiness for global function values.

## Impact

One shared checker predicate, its focused tests and language documentation. No new function type syntax, native representation, hot migration or host API.
