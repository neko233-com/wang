## Why

Checked `Result.Try` already supports a local binding. A synchronous helper that only forwards the result, potentially widening the Ok scalar, should not require an artificial binding and second statement.

## What Changes

Recognize the exact typed return `return Result.Ok(Result.Try(input));`. Reuse the existing checked propagation instruction with a success-return destination, not a new expression-level exception or second evaluator. Preserve local-binding and all unmarked code.

## Capabilities

### Modified Capabilities
- `language-core`: direct typed return as a second supported Result propagation position.

## Impact

The shared return control plan, VM/Cranelift and analyses. Narrow synchronous scalar support only; no generic expression context, runtime C, async/await changes or public ABI.
