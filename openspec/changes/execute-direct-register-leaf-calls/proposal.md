## Why

A verified scalar caller still materializes a Vec<Value> and a boxed return even when its same-module callee has a verified scalar register body. Remove that argument/result materialization for a small, proven edge without losing normal call behavior.

## What Changes

- Admit ordinary same-module synchronous leaf register programs to word-to-word calls.
- Retain the existing typed bridge for imported, nonleaf, or unsupported callees, including structured global and I/O effects.
- Use one shared depth, error trace, analysis and profiling path. Keep all generation, mode and ownership exclusions.
- Verify actual direct dispatch and trap parity through source, archive and a fresh ordinary Win64 PE.

## Capabilities

### Modified Capabilities

- `foundation`: a direct private register call edge for checked scalar leaves.

## Impact

W1 private register compiler/executor and VM invocation bookkeeping; one additive host analysis count, fixtures and docs/spec. No language shape, checker, AOT/C, CLI wire protocol, archive content or public bytecode change.
