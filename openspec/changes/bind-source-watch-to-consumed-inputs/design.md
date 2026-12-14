## Observation boundaries

For a previously watched source, a poll can see valid B, a check can fail on C, then the editor can restore B before the failed snapshot is recorded. The previous precedence selected B and hid the repair. Prefer existing recorded evidence of the rejected bytes, including a local sibling decode failure. Fall back to the pre-attempt sample only when no such evidence exists.

A source-watch loader hashes the TOML string used to parse a resolved path dependency, keyed by the same canonical package root as its lock. Only a successful loader result carries this evidence forward. A loader rejection still discards these observations, without adding a failed external package to the retry graph. A successful loader followed by checker rejection keeps the exact accepted configuration inputs for retry but does not replace the prior checked program.

## Cache and lifecycle

A checked hit still needs fresh resolution, authorization, identical effective policy, lock evidence and checked modules. Only the content baseline is refreshed when the parsed dependency manifest changed without changing those inputs. Take the snapshot for the latest successful session attempt before starting the next attempt. No extra source read, manifest read, retained program or watcher process is required.

## Remaining boundary

The caller supplies an already materialized root `Project`, which may be synthetic or may override the discovered entry. Its original raw manifest bytes are not available here. A root fix would need a single-read discovery receipt, not a later disk sample or a serialization of the project. Git/cache manifest behavior and native identity framing are unchanged.
