## ADDED Requirements

### Requirement: Exclusive lexical write windows over packed binary32

An immutable `let` of exact type `PackedWrite<float32>` may bind `owner.WriteSpan(start, count)` in a checked nested synchronous block. It SHALL exclusively loan that packed owner until lexical exit, with no escaping value, backing address, or ABI. This does not alter ordinary List or existing PackedRead permissions.

#### Scenario: Acquire and edit checked elements
- **WHEN** acquiring an exclusive window over N elements
- **THEN** start and count are int32 element counts evaluated once left to right, with `0 <= start <= N` and `0 <= count <= N - start`; an empty end window is valid
- **AND** only Len, Get and Set are supported; Get returns a scalar and Set evaluates index then value once before validating the relative index and replacing one binary32 lane
- **AND** rejected bounds do not change any lane, length or capacity; already evaluated argument effects are not undone

#### Scenario: The canonical owner is reserved
- **WHEN** the write window is live, including inside nested blocks
- **THEN** the owner and every alias reject Len, Capacity, Get, Set, TryPush and any additional window; a live read window also prevents acquiring a write window
- **AND** normal exit, return, error, break or continue end the exited lexical loan; a separately created owner in another function remains independent

#### Scenario: No value or backing escape
- **WHEN** a write window is rebound, aliased, cast, stored, passed, returned, used as a byte buffer, or carried across async or ABI boundaries
- **THEN** the checker refuses the use rather than creating a general view value, pointer or runtime reflection carrier
