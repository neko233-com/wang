## Design

Both executors select the same Task await expression ID, instruction ordinal, capture ordinal and result binding at each resume PC. The middle range allows only straight-line local immutable bindings and the existing proven no-blocking effect subset. The original direct async function never uses these stages.

Four capture slots and three spill slots hold the first Bool and at most one additional scalar and retained integer Arc. The Arc must clone a captured Arc. Native emits an initialized owner mask after staging private values, and leaves lexical cleanup intact; VM uses checked optional internal storage. The second step borrows frame ownership while running, and the unique terminal cleanup drops initialized ownership before publication.

The predecessor relinquishes execution before re-registering. Each target/generation is claimed once. Direct cancellation can remove a dormant ticket, prevent rearming, or stop delivery of a queued result. Both phases use a single capacity slot and exit ticket. PE starts only ready workers, hosted and VM use ready pools. No unsupported synchronous fallback.
