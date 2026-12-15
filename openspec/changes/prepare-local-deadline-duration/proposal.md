## Why
A continuation cannot currently give a short calculation its own local name before starting a deadline. Its author must inline the duration or keep a synchronous wait that occupies a worker.

## What Changes
- Admit one checked immutable int32 duration local in the existing explicit resumable deadline prefix.
- Require that local to be the deadline's sole direct duration operand and forbid reading it after suspension.
- Reuse the existing deadline, wait registration, continuation frame, cancellation and cleanup rules. Ordinary Join, Select and WaitGroup are unchanged.

## Capabilities
- Modified capability: async-await (experimental local deadline preparation).
