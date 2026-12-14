## Context

The interpreter is the semantic reference. Its generic structural comparator checks a depth limit before inspecting nodes, recognizes identity at each concrete container, then compares length and ordered elements. Scalar floats use IEEE equality.

## Decisions

1. Compare checked types by concrete container kind/element path once. The existing plan names the next scalar, nested sequence or depth cutoff; it does not evaluate operands. Native lowering consumes a child plan rather than rediscovering types through generic binary dispatch. Both operand expressions still run once left to right.
2. Emit at most 33 comparison levels, mirroring the VM's existing cutoff after depth 32. At the deepest visited container alias and empty pair equality still apply; the next item comparison returns false without dereferencing it. This preserves deeper programs' existing dynamic comparison result without unbounded native expansion.
3. Keep VM structural value equality as the authority, including generic/dynamic users. For exact concrete native sequences that reach a not-yet-supported leaf type, return a specific compile error rather than use pointer identity. No erased backing tag or read-only conversion is added.
4. Reuse existing container slots, lengths, scalar equality and default build and test entry points. Prove mutation/order, mixed concrete nesting, NaN aliases, signed zero, depth cutoff and unsupported scalar/opaque leaves.

## Non-goals

General dynamic equality, classes, maps, backing identity across Array/List or readonly, concurrent mutation, changes to pointer representation or arbitrary comparisons.
