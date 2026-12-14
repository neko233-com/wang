## Why

Existing checked scalar Results can carry recoverable failure, but composing a parser required repeating an exhaustive match and return by hand. `Result.Try` was rejected as an unknown name.

## What Changes

Recognize explicit `Result.Try(input)` as a whole local initializer in an ordinary synchronous function returning an inline Result. On success bind the exact input Ok scalar; on failure repack the same Err payload for the function's return layout and run ordinary cleanup before return.

## Capabilities

### Modified Capabilities
- `language-core`: explicit checked propagation for existing inline scalar Result.

## Impact

Shared statement IR, ordinary checker/VM/Cranelift, read-only flow projection and fail-closed scoped analysis. No new grammar token, general expression propagation, runtime C, or ABI.
