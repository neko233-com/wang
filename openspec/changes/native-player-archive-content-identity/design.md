## Observation and admission

Seed the observer with the exact checked initial bytes. Keep each watch observer bound to the original consumer. Stream SHA-256 with 8 KiB scratch; read a changed candidate into an immutable buffer and derive its digest from exactly those bytes. Compare it to the last observed digest again before decoding. The digest deduplicates observations, not installed generations, and performs no authenticity or admission check. The native consumer still checks the target, ABI, capability policy and project before queuing, and the VM still checks migration at its safe point.

## Shutdown and costs

Reuse the existing 200 ms stop-channel wake and join. On native watcher shutdown we stop between read chunks and before decoding when possible; this cannot interrupt a blocked OS read or an already started check. One-shot never starts the watcher. Idle polls read the entire file without retaining bytes or type-checking. Changed samples can need a second read and a candidate allocation. Polling still cannot observe every intermediate write. No bandwidth or latency benchmark is claimed.
