## Why

The private Windows deadline service already completes real Task records and wakes checked Task Join continuations without occupying a worker. Expose the smallest checked ordinary-source use so programs can delay or cancel a task without blocking Time.SleepMs or requiring a per-timer worker.

## What Changes

- Introduce experimental `Task.AfterMs(ms)`, accepting one bounded signed literal and returning a scoped Task.
- Use the same single timer reactor, existing terminal publisher and existing Task/continuation tickets in Windows VM and self-linked PE.
- Reject unsupported call contexts and execution modes explicitly before code emission or VM state migration.

## Capabilities

### Modified Capabilities

- async-await: checked Windows timer Task and existing authenticated nonblocking consumption.

## Impact

Windows x64 MSVC VM plus self-linked native builds using --no-plugins; a private native runtime symbol with no callback or additional continuation ABI. Hosted execution, other native targets, Wasm, ordinary async and hot reload are not expanded.
