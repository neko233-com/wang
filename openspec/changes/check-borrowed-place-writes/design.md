## Decisions

Use checked store places and resolved call target/type identity, not spelling.
The opt-in proof tracks the destination separately from references contained
in an owned wrapper; a projection may conservatively include any borrowed
child. Union at live path joins and recompute after reassignment.

Limit this new check to the entry package with potential checked direct
reachability from main, tests or global initialization. A standalone
library without an app/test root checks its own declarations. Boundaries
around package dependencies, erased provenance, host calls and unknown
effects do not receive a read-only proof. Own class receivers and methods
keep their existing behavior, while the previous receiver escape check
still runs separately. Explicit var parameters and exclusivity are deferred.
