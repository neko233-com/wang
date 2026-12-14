## Decision

At an executable local binding, record a checked direct Arena.Begin call's site as its frame origin. A directly bound Alloc from that local shares the origin. Provenance is deliberately intra-function and lexical: there is no propagation through ordinary calls, alias copies, storage, or assignments to an existing binding. This prevents a repeated Begin inside a loop from standing for an escaped frame from a previous iteration.

A checked End marks active locals of that exact origin. The existing branch/loop join records that a local may already be ended on an incoming path. Checked Get and Alloc consult that fact, while Len and repeated End keep their existing behavior. Branches that return and do not reach a use do not poison it. Fresh and shadowed direct bindings in independent frames remain distinct. Both backends continue to apply their runtime guards to unproved cases.
