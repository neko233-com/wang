## Why

A checked source program can already use a single typed JoinResult to recover from a narrowly authenticated worker rejection. Packaging the same one-shot Server program into a source-only ABI 2 archive currently refuses it, requiring callers to redesign failure handling at deployment.

## What Changes

- Allow the exact original single int32 worker and a bounded return match in stock Win64 Server ABI 2 archive execution.
- Preserve ordinary Task.Join, ownership, hard failure, isolated terminal, archive format, and all other existing restrictions.

## Capabilities

- Modified: `async-await`.
