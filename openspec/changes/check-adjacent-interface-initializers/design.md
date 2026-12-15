## Context

A checked Set identifies its destination, not its future value. Earlier
initializers might already have launched another writer. The ordinary
immutable receiver summaries cannot carry a class inferred from this store.

## Decisions

1. Walk the existing global order once. Before the candidate, allow only
   non-hot defaults, plain literal values, resolved global reads and checked
   class constructors with all fields supplied by plain literals. Interpolated
   strings and all calls are outside that list. A hot declaration closes the
   window; the first non-passive initializer consumes it even on a miss.
2. The entire initializer must call one synchronous, unannotated, non-generic
   Wang helper without parameters. Its entire checked body must be a global
   Set of a fresh literal-field class followed by return of a direct interface
   method with no arguments or only plain literals. Require matching module,
   slot, checked type, explicit implementation and selector, not a spelling
   match. The helper has no intervening instruction, opaque operand or branch.
3. Queue only the selected synchronous method after the ordinary helper in
   this root. Keep its slot-read check first, including the existing rank for
   a not-yet-initialized receiver. No mutable receiver is installed in the
   immutable class table, helper facts or other roots.

## Boundaries

This is not a general effect analysis, a lock, or a guarantee about concurrent
host access. Unknown shapes keep existing behavior. Removing this root-local
edge restores the old analysis without changing runtime dispatch.
