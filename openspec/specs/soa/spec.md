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
The standalone example MUST use integer-only seeded initial conditions, a
fixed step schedule, and compare both weighted coordinates each frame against
an independent closed form before printing one record per frame.

#### Scenario: Same input on two backends
- **WHEN** VM and native run examples/particle_replay.wang
- **THEN** both return zero with identical 10000-line output, starting with 1:6672:-8769 and ending with 10000:1106562:-868683.
