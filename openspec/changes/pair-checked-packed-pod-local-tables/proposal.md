## Why

An ordinary collision or pose update needs previous and current tiles alive at once. The checked fixed POD table already provides real contiguous rows, but the checker and both executors currently allow only one table per function. Splitting the update into helper calls cannot make two places coexist without changing the data model.

## What changes

Allow up to two checked outer-local POD tables per existing ordinary function scope. Keep the existing one-to-eight-row bound per table, exact declared record identities and alignment, and whole-row replacement only on a direct indexed var. Each table has its own physical payload.

## Non-goals

No generic or first-class arrays, heap boxing, field-of-row writes, other ownership shapes, effect admission, tasks or ABI change. This does not close arbitrary containers or establish whole-program allocation counts.
