## Design

A source-watch attempt uses a freshly discovered project and the loader's already established checked-config mode. It validates each consumed lock once and resolves its dependencies against that exact lock. The check candidate compares entry index, ordered module ids, paths, package roots, dependency flags, resolved aliases and actual source paths/text; identical parsed source Arcs provide a fast equality path. A local AST is derived solely from those exact bytes in the same compiler process. The previous proof must also match the selected profile, effective allow (including open vs restricted), deny/prune set and root-qualified consumed lock digests. Build metadata and watched paths come from the new load.

The session keeps one weak checked-project reference, not an old VM generation or registry. An expired reference, input mismatch or check failure cannot supply a hit. Routine manifest validation, import authorization and VM candidate publication apply even with a hit. In-process use fixes the checker/build options, VM target and compiler image. The comparison does not establish a reusable binary or trust any external cache.

## Limits

No per-module semantic invalidation, stale-entry prevention beyond freshly resolved inputs, persistent artifact or cross-process key, cancellation protocol, editor integration or latency guarantee. The existing content poller's discovery limits remain unchanged.
