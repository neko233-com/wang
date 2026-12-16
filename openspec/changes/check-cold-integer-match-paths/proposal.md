## Why

The cold required-global scan followed every integer match arm even when a
checked literal made a forward read unreachable. This rejected valid initial
class state before any executor ran.

## What Changes

- Track exact signed or unsigned checked integer subject values using the
  existing representation and integer cast semantics.
- Preserve subject effects, reachable guards and results, and guard
  fallthrough. Unproved subject or pattern identity stays conservative.
- Leave runtime matching, type checking, exhaustiveness and other operations
  unchanged. No generic constant evaluator, foreign callbacks or dynamic
  dispatch are inferred.

## Capabilities

### Modified Capabilities

- `language-core`: Check cold initializer effects only along proved integer match paths.

## Impact

The shared checked cold initialization scan; no runtime or ABI changes.
