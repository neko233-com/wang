## Why

The built-in scalar `Result` spell its error arm `Result.Err`. The arm is the carried error payload, and `Err` collides with the legacy nominal `Result.Err` name that other Wang code and tooling still use for plain enums. B05 requires one unambiguous spelling for the built-in arm: `Result.Error`.

## What Changes

- Rename the built-in constructor and match pattern `Result.Err(...)` to `Result.Error(...)` in the checker and every bundled Wang source, fixture, stdlib module tests, documentation and Rust snippet.
- Reject the old built-in spelling explicitly at check time with `E_RESULT_ERR_REMOVED` in value, constructor and match-pattern positions.
- Adopt the official enum naming convention: custom enums use a strong `Enum` prefix (for example `EnumResult`), avoiding collisions with built-in `Result` / `Option` and ordinary classes. Update official examples, docs and tests to the prefixed style; scoped custom enums keep both `Error` and `Err` variants, and the internal arm tag, layout, C ABI and error codes are unchanged.

## Capabilities

### Modified Capabilities
- `language-core`: built-in `Result` error arm surface (`Result.Error`) and explicit rejection of the removed `Result.Err` spelling.

## Impact

`crates/wang-core/src/types.rs`, `crates/wang-core/src/checker.rs`, bundled stdlib and tests, docs and this change. No storage layout, no tag-bit change, no new syntax.