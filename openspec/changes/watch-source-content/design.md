## Decision

Hash regular tracked files in fixed-size buffers. Include missing/unavailable state; do not treat mtime or length as file identity. Compare against the compiler's retained source bytes, and do not overwrite known configuration observations after a build attempt. Existing parse-cache hits still verify exact text and the checker reruns; digests are not authorization or cache keys.

The snapshot is polling, not a filesystem transaction. It doesn't add subscriptions for unresolved imports or switch VM module policy. Archive handling does not change. Diagnostic counters are opt-in and measure the checked build rather than VM installation.
