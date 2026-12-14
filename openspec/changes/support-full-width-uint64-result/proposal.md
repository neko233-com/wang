## Why

A full-width unsigned successful value and a recoverable signed error cannot fit the established tagged I64 encoding. Reusing the checked split carrier avoids both an integer sentinel and a heap object.

## What Changes

- Support the exact checked `Result<uint64, int32>` shape in ordinary Wang locals, direct calls, returns, equality and exhaustive typed matching.
- Propagate through existing `Result.Try` forms across packed and split Result shapes when the error types agree.
- Preserve all established packed words and reject wider, erased, host or aggregate cases outside this slice.

## Capabilities

### Modified Capabilities

- `language-core`: adds a private full-width unsigned Result specialization and its existing propagation forms.

## Impact

Core sum resolution and editor payload hints, native checked sum lowering, syntax-neutral documentation and targeted VM/Win64 tests. No C, runtime object, parser, function signature syntax, host ABI or aggregate layout changes.
