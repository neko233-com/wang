# soa

## Purpose
Define the Wang library's packed int32 column layout, bounded bulk operations,
and reproducible integer particle workload. This does not prescribe the VM
representation of the layout value or a native pointer ABI.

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
