# soa

## Purpose
Define the Wang library's packed int32 columns, bounded bulk operations,
reproducible integer particle workload and optional numeric access to fixed
binary32 rows. This does not prescribe a VM representation or native pointer ABI.

## Requirements

### Requirement: Reusable layout and byte ownership
The package MUST return an immutable Int32Layout describing rows, columns
and allocation size. Allocation and wrapping MUST validate the same shape,
including signed byte-offset limits, and require exactly four bytes per cell.
Wrapped storage MUST be shared rather than copied. Every access rechecks the
backing length. Column-major signed little-endian offsets remain unchanged.

#### Scenario: Layout outlives a local name
- **WHEN** a copied layout is used to wrap one buffer twice
- **THEN** the two tables observe each other's writes, and the layout remains independent of subsequent reassignment of the original variable.

#### Scenario: Mismatched or impossible shapes
- **WHEN** a table would exceed 2147483647 bytes, or wrapped storage differs from the calculated size by one byte
- **THEN** construction fails before touching the buffer.

### Requirement: Checked integer bulk kernels
The table MUST support filling a destination column and computing
dst = dst + src * scale modulo 2^32 over a half-open range. A complete
four-element block uses SIMD. A tail MUST use individual cell accesses
without crossing into adjacent columns. Invalid ranges, columns or lengths
MUST return false before any mutation.

#### Scenario: Tail and overlapping operands
- **WHEN** an operation targets the same column as its source and the range contains a vector and up to three tail rows
- **THEN** each row uses its own previous value once, even when the arithmetic wraps; rows outside the range remain unchanged.

#### Scenario: Empty range and arithmetic bounds
- **WHEN** count is zero at the end of a valid column
- **THEN** the operation succeeds without access, but a negative count, excessive count or out-of-range column fails without writing.

### Requirement: Reproducible particle replay
The standalone example MUST use integer-only seeded initial conditions and compare both weighted coordinates each frame against an independent closed form before printing one record per frame. The optional exact argument 0, 1 or 2 specifies the initial phase of the fixed 1, 2, 3 tick schedule; missing argument means 0. The fixture comparator MUST identify the first differing, missing, extra or malformed observed frame. Exact matching recorded coordinates do not assert general state identity.

#### Scenario: Same default input on two backends
- **WHEN** VM and native run examples/particle_replay.wang without program arguments
- **THEN** both return zero with identical 10000-line output, starting with 1:6672:-8769 and ending with 10000:1106562:-868683.

#### Scenario: Injected phase or first divergence
- **WHEN** VM and default Windows native run the example with identical explicit phase 2
- **THEN** both produce identical bytes across all 10000 observed frames, with a first record of 1:6782:-8855.
- **AND WHEN** an otherwise valid recording uses a different phase or differs at a later frame
- **THEN** the fixture checker identifies the first observed mismatch and displays the two record values.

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

### Requirement: Complete fixed particle state before emission

For each of the 10,000 frames of the seed 233 replay, the example MUST check all 32 signed integer cells against fixed per-row initial data and scalar elapsed-time equations before checking and emitting the existing moments. The first mismatch MUST fail with frame, field (x, y, vx, vy in this order), zero-based row (ascending within a field), expected and actual values. The program arguments, normal output and library API MUST NOT change.

#### Scenario: Weighted moments alone would miss two changes
- **WHEN** a private phase-2 fixture adds 2 to x at row 0 and subtracts 1 at row 1 after the frame 5000 update
- **THEN** both weighted moments are unchanged, but checking stops before printing that frame with x row 0 expected 9639, actual 9641

#### Scenario: No next update to expose a velocity change
- **WHEN** a private phase-2 fixture changes vy at row 7 from 1 to 2 after the last update
- **THEN** frame 10000 reports vy row 7 expected 1, actual 2 and the healthy prefix ends at frame 9999

#### Scenario: Healthy default and phase-2 recordings
- **WHEN** no state changes outside the specified updates
- **THEN** each execution retains all 10000 original records byte for byte without extra output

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

### Requirement: Opt-in numeric access to binary32 rows

Directly importing `soa_float` MUST expose `get(row: int32) -> float32` and `set(row: int32, value: float32)` on `soa.Float32Column`, equivalent to `soa_float.read` and `soa_float.write` with the receiver first. They MUST apply Math binary32 bitcasts to the existing checked raw methods, not duplicate storage or use numeric casts. The package MUST NOT grant Math or make a raw `soa` import require it.

#### Scenario: Aliased column and ordered operands

- **WHEN** the receiver, row and value expressions mark successive calls before storing -12.5 in row 1 of a three-row column
- **THEN** each runs once in source order, an existing byte alias shows 00 00 48 c1 at offset 4, and the store leaves adjacent rows intact

#### Scenario: Numeric and raw bit patterns

- **WHEN** a caller transfers either zero sign, the smallest positive subnormal, positive infinity or raw NaN 0xffc12345 through numeric reads and writes
- **THEN** non-NaN bits round-trip, reading does not rewrite the source, and the numeric NaN store writes 0x7fc00000, not the original payload

#### Scenario: Raw-only policy and package alias

- **WHEN** a profile allows the two packages and their other dependencies but explicitly denies Math
- **THEN** raw access still checks successfully and importing `soa_float` even under an alias reports `E_MODULE_DENIED` for Math; permitting Math allows the same typed source

### Requirement: Ordered binary32 column dot product

`soa_float.dot_bits(left, left_start, right, right_start, count)` MUST check both row windows before reading any element and never write either column. From positive zero it MUST sum products in increasing relative row order, rounding each multiply and each add to binary32 separately. Complete four-row blocks use checked SIMD products; only the remaining rows use scalar products. The return type is `Result<uint32, int32>`, with success bits from `Math.Float32ToBits`.

#### Scenario: Reject without producing a partial result

- **WHEN** count is negative or a window has inconsistent storage, a start outside zero through rows, or count greater than rows minus start
- **THEN** reject in priority order: Err(1) for negative count, Err(2) for left, Err(3) for right, without overflowing when a start or count is INT32_MAX

#### Scenario: Empty and overlapping windows

- **WHEN** two starts equal their column lengths and count is zero
- **THEN** return Ok(0); overlapping reads of rows 0 through 4 and 1 through 5 of the same column [1, 2, 3, 4, 5, 6] instead give Ok(0x428c0000) for 70

#### Scenario: Block boundary and scalar tail

- **WHEN** products at different row offsets are [B, 1, -B, B, 1, -B, 3, 2, 5] with B = 2^24
- **THEN** the first eight products give 5 and all nine give 10, without resetting the sum between blocks, fusing multiply-add or reading padding

#### Scenario: Exceptional values are data

- **WHEN** the sum becomes NaN from a NaN operand or opposite infinities
- **THEN** return Ok(0x7fc00000) and leave all input bits, including raw NaN payloads, unchanged

### Requirement: Identical columns reuse the original scaled-add operand

After existing shape, column and window validation, Int32Table.try_add_scaled MUST reuse one original value for both operands when the source and destination index the same column. This applies to full SIMD blocks and scalar tails. Distinct columns MUST retain the original read order, and both paths MUST retain existing signed int32 result wrapping and store behavior.

#### Scenario: Full block and tail use original alias values
- **WHEN** a legal same-column interval spans complete groups of four rows and a short suffix
- **THEN** each packed group or scalar value is loaded once before its write, with arithmetic equivalent to applying the original add-scaled formula to the old value

#### Scenario: Distinct fields and rejected shapes keep their behavior
- **WHEN** the source and target columns are distinct, or the table shape or row interval is rejected
- **THEN** distinct valid columns preserve both original operand reads, whereas rejection returns false before payload reads or writes; neither behavior changes any column or row outside the accepted destination window
