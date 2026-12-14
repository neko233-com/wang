## ADDED Requirements

### Requirement: Stable row-index ordering

`Int32Table.try_order_rows(dst, key, start, count, descending) -> bool` MUST write absolute row numbers for [start, start + count) to the corresponding destination cells in signed int32 key order. The bool descending reverses only the key order. Equal keys always use increasing original row number. Ignore previous destination contents. Do not modify keys, payload columns or destination cells outside the window.

#### Scenario: Nonzero window with ties
- **WHEN** rows 2 through 5 have keys [3, -1, 3, -1]
- **THEN** ascending indices are [3, 5, 2, 4] and descending indices are [2, 4, 3, 5]

#### Scenario: Equal keys in the full signed domain
- **WHEN** the first and last of three rows hold INT32_MIN, and the other holds INT32_MAX
- **THEN** descending order emits 1, 0, 2 without comparing by subtraction

### Requirement: Checked index ordering workspace

Ordering MUST validate the full table shape, backing length, distinct valid columns and row window before any writes. On failure return false and preserve the entire buffer. On success return true. Use only the destination window and constant additional algorithmic space, with nonrecursive O(n log n) worst-case work and no overflowing index arithmetic.

#### Scenario: Empty and aliased columns
- **WHEN** the window is empty at the end of a valid table
- **THEN** distinct valid columns succeed without data access, while using the key as the destination fails without mutation

#### Scenario: Invalid range
- **WHEN** the row count exceeds the remaining rows or the backing buffer length is inconsistent
- **THEN** reject before initializing any destination index
