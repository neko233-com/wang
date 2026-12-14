## Why

Native emission stops at a lexical terminator, but native retention scans every checked statement, so a never-emitted call can prevent safe module pruning. On the same real Windows VM and PE, direct return, nested lexical return, break and continue already suppress the observed effects; only the retention list disagrees.

## Scope

Shared conservative typed Body prefix in VM, Cranelift emission and native retention. Keep the source checker, IR inspection, task closure proofs, calls, cleanup and runtime intact. No all-path branch merging, constant-folded branch/loop reachability or Boolean simplification.
