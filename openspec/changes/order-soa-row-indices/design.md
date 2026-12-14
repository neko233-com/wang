## Context

A particle table already knows its row count, column layout and backing capacity. The caller can reserve a column for draw indices without moving positions, velocities or any external row references.

## Goals / Non-Goals

Provide stable signed-int32 ordering and repeatable absolute indices over a contiguous window. No generic comparator, physical row permutation, multikey chaining, persistent index maintenance, concurrent mutation or claim of frame-time or allocation guarantees.

## Decisions

- Require distinct key and destination columns in one validated table. Reuse contains_rows before initialization. Ignore old destination values and build a permutation of the original absolute rows.
- Use an iterative binary heap holding the last item in the desired order at its root. Compare the key directly in the requested direction. Break ties by putting the larger absolute index later, even in descending mode. The resulting total order is unique: the heap itself need not be stable. A reversal of the complete ascending output would break ties.
- Order only the destination window. Keep offsets relative to start while finding children. Compute 2*i+1 only for i < size/2, so the left child is below size. Access a right child only when present. A prechecked start + count fits in the table.

## Risks / Trade-offs

Heapsort bounds worst-case time and uses only a constant number of local variables beyond the chosen output, but indexed key reads can have poor locality. No per-frame timing or runtime allocation bound is implied. The caller rebuilds after key updates. Revert this additive method, example, tests and docs together to roll back.
