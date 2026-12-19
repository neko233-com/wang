## Why

The built-in scalar `Result` spell its error arm `Result.Err`. The arm is the carried error payload, and `Err` collides with the legacy nominal `Result.Err` name that other Wang code and tooling still use for plain enums. B05 requires one unambiguous spelling for the built-in arm: `Result.Error`.

## What Changes

- Rename the built-in constructor and match pattern `Result.Err(...)` to `Result.Error(...)` in the checker and every bundled Wang source, fixture, stdlib module tests, documentation and Rust snippet.
- Reject the old built-in spelling explicitly at check time with `E_RESULT_ERR_REMOVED` in value, constructor and match-pattern positions.
- Leave user-defined enums named `Result` untouched: both `Error` and `Err` variants keep their existing resolution, and the internal arm tag, layout, C ABI and error codes are unchanged.

## Capabilities

### Modified Capabilities
- `language-core`: built-in `Result` error arm surface (`Result.Error`) and explicit rejection of the removed `Result.Err` spelling.

## Impact

`crates/wang-core/src/types.rs`, `crates/wang-core/src/checker.rs`, bundled stdlib and tests, docs and this change. No storage layout, no tag-bit change, no new syntax.