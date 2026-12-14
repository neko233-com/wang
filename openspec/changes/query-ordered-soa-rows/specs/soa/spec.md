## ADDED Requirements

### Requirement: Validate a stable row order without changing the table

`Int32Table.is_ordered_rows(index, key, start, count, descending)` MUST validate distinct columns, table shape, exact backing and the full window, then check that its index cells are a permutation of the same absolute row numbers in signed key order. Ties MUST use increasing row numbers in both directions. Check each row before following it. Return false on failure. Use O(count) work and constant algorithmic workspace without writes.

#### Scenario: Ties and stale indices

- **WHEN** the keys at rows 2 through 5 are [3, -1, 3, -1]
- **THEN** ascending [3, 5, 2, 4] and descending [2, 4, 3, 5] validate, while a swapped tie, duplicate, out-of-window row or key edit breaking the order fails
- **AND** validation does not refresh or otherwise change the index

### Requirement: Binary bounds in an ordered index

After ordering or full validation, with no intervening key or index mutation, `lower_bound` and `upper_bound` MUST return absolute index-column slots before and after the queried key group in O(log(count + 1)) work with no writes. Ascending uses the first key >= and > the query, descending uses <= and <. The window end is a legal insertion slot. Both MUST reject invalid shape, storage, columns, window or a visited out-of-window row with -1 before following that row.

#### Scenario: Bounds include an entire tied layer

- **WHEN** the descending index at slots [2, 6) resolves to keys [3, 3, -1, -1]
- **THEN** the bounds of 3 are 2 and 4, those of 2 are both 4, and those of -2 are both 6

#### Scenario: Checked probes are not an implicit linear validation

- **WHEN** an alias changes the index after the last successful ordering
- **THEN** the caller must revalidate or rebuild before querying; binary search checks visited row numbers only and does not certify unvisited slots or detect arbitrary stale order

### Requirement: Closed key interval to half-open slot interval

`ordered_range` MUST use the same preconditions and logarithmic, read-only bounds to select all keys in [min_key, max_key] in either direction. The result `Int32OrderRange` holds int32 `start_slot` (inclusive) and `end_slot` (exclusive). No match MUST give equal insertion slots. Reversed numeric endpoints, a failed bound or inconsistent slot order MUST return (-1, -1), never a partial range. Comparisons MUST work at both signed extremes.

#### Scenario: Insertion is distinct from failure

- **WHEN** an empty window begins at slot 5 of a valid table with distinct columns
- **THEN** it validates, both bounds are 5 and the full int32 interval gives [5, 5), but reversed endpoints or identical columns give (-1, -1)

#### Scenario: The second bound encounters an invalid row

- **WHEN** the first search succeeds but the second visits an out-of-window row
- **THEN** both returned slots are -1 and all table bytes remain unchanged
