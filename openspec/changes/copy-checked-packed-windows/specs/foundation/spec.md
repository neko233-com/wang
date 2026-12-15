## ADDED Requirements

### Requirement: Atomic range copy between two checked packed windows

An active `PackedWrite<float32>` MAY call `CopyFrom(reader, dstStart, srcStart, count)` with a named active `PackedRead<float32>` of a different local owner in the same synchronous frame. The implementation MUST validate both complete ranges before a write. The reader is a checked place, not a first-class argument. Neither window or its backing is retained or exposed.

#### Scenario: Preserve both logical extents
- **WHEN** the three signed int32 scalar operands are supplied
- **THEN** they are evaluated once from left to right while both loans stay live
- **AND** each relative start and the full count must fit its logical window, and both translated ranges must fit the actual owner lengths before copying
- **AND** a range miss returns false with both owners unchanged; zero count succeeds without reading or writing a lane only if both empty ranges fit

#### Scenario: Transfer existing binary32 words
- **WHEN** both ranges fit on independently allocated owners
- **THEN** the destination lanes receive the corresponding existing binary32 words, including signed zero, subnormal and canonical numeric NaN
- **AND** no lane outside the destination changes, the source is untouched, lengths/capacities stay fixed and the transfer itself needs no allocation, callback or extra ownership token

#### Scenario: An unproved window is not an operand
- **WHEN** the source or destination is not active, the source is not a named read loan, ownership is not independent, or the operation would cross a task or value boundary
- **THEN** the checker rejects the call rather than forwarding a generic view or allowing the suspended parent to act

## MODIFIED Requirements

### Requirement: Exclusive lexical write windows over packed binary32

An immutable `let` of exact type `PackedWrite<float32>` may bind `owner.WriteSpan(start, count)` in a checked nested synchronous block. It SHALL exclusively loan that packed owner until lexical exit, with no escaping value, backing address, or ABI. This does not alter ordinary List or existing PackedRead permissions.

#### Scenario: Acquire and edit checked elements
- **WHEN** acquiring an exclusive window over N elements
- **THEN** start and count are int32 element counts evaluated once left to right, with `0 <= start <= N` and `0 <= count <= N - start`; an empty end window is valid
- **AND** ordinary lane operations are limited to Len, Get and Set; Get returns a scalar and Set evaluates index then value once before validating the relative index and replacing one binary32 lane
- **AND** rejected bounds do not change any lane, length or capacity; already evaluated argument effects are not undone

#### Scenario: The canonical owner is reserved
- **WHEN** the write window is live, including inside nested blocks
- **THEN** the owner and every alias reject Len, Capacity, Get, Set, TryPush and any additional window; a live read window also prevents acquiring a write window
- **AND** normal exit, return, error, break or continue end the exited lexical loan; a separately created owner in another function remains independent

#### Scenario: No value or backing escape
- **WHEN** a write window is rebound, aliased, cast, stored, passed, returned, used as a byte buffer, or carried across async or ABI boundaries
- **THEN** the checker refuses the use rather than creating a general view value, pointer or runtime reflection carrier
