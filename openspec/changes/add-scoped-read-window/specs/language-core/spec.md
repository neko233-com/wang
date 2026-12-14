## ADDED Requirements

### Requirement: Non-escaping read-only Bytes window
`Bytes.WithReadWindow(owner, start, end, reader)` MUST borrow one half-open checked range of an unexposed fresh local byte buffer for one synchronous call. It MUST reuse the original payload and expose only Len, Get or an indexed read to a checked direct same-module reader; the only result is int32. A rejected owner, unsafe reader or invalid range MUST NOT call the reader.

#### Scenario: Window over the original bytes
- **WHEN** a checked reader inspects a valid subrange
- **THEN** VM and native execution observe those bytes of the original owner without a payload copy; the native descriptor occupies only a caller-stack temporary.

#### Scenario: Rejected access
- **WHEN** an owner has been aliased or a reader might retain, mutate, dispatch, spawn, escape or expose the view
- **THEN** ordinary checking rejects the operation before evaluation.

#### Scenario: Bounds and compatibility
- **WHEN** the ordered range exceeds the buffer or existing int32 length limit
- **THEN** execution fails before pointer arithmetic or reader entry; an empty range at the end is valid. Existing raw mutable and copying operations keep their behavior.
