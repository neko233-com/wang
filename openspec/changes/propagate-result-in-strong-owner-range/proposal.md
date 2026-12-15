## Why

A private synchronous batch can already replace a local strong owner, and a checked scalar Result can already return a recoverable error with cleanup. On Win64 the combination was rejected solely because its one Result.Try binding was inside a range. The VM already executes that ordinary control flow.

## What Changes

- Admit one checked immutable scalar Result.Try site inside a nonnested signed int64 exclusive range in the existing local strong replacement proof.
- Reuse the existing Err return and lexical cleanup, and leave all other range execution, ownership and Result paths unchanged.
- Add a finite healthy consumer with success, a recoverable second-iteration error and an empty range.

## Capabilities

### Modified Capabilities
- ownership-memory: cleanup on an admitted recoverable Result edge in an ordinary Win64 range.
