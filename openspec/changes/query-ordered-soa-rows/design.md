## Context

The index created by `try_order_rows` contains absolute entity row numbers in a caller-selected column. Two tables may wrap the same mutable bytes. The order is not maintained automatically and there is no revision counter.

## Goals / Non-Goals

Allow a validated render queue to select exact layers, find missing-layer insertion positions and restrict drawing to a closed band. Do not reorder simulation fields or change the sort. Do not introduce a cache, snapshot, generic comparator, concurrent mutation guarantees or a new ownership model.

## Decisions

- Reuse `contains_rows` for shape, exact length and checked window arithmetic. The index and key must be different valid columns, even for count zero. Check each retrieved absolute row against the original window before reading its key.
- A full scan uses the existing `later` comparator on each successive (key, row). The order is strict, including ascending row tie-breaks, so a repeated row cannot occur. Exactly count distinct elements drawn from a domain of count legal rows prove a permutation without a bitmap. This proves current order, not that no edit ever occurred.
- Binary searches split [left, right) at left + (right - left) / 2. Lower skips only keys before the query in the selected direction. Upper also skips ties. Neither subtracts keys, negates INT32_MIN nor increments INT32_MAX. For descending ranges search from max_key to min_key without reversing tied rows.
- The half-open result is a two-int32 value, not a view or proof token. On a failed bound discard both positions. A valid empty result has equal nonnegative slots. A caller must not dereference the end slot.

## Risks / Trade-offs

Fast search only checks visited indices. It cannot detect arbitrary stale order, unseen bad slots or concurrent mutation. Rebuild or perform one linear validation after edits and before a new batch; keep the table stable during use. Work is linear for validation and logarithmic for bounds, using a constant number of scalar locals; no runtime allocation or latency guarantee. Revert this additive API together with its new callers if necessary.
