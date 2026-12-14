## ADDED Requirements

### Requirement: Full-width unsigned Option

Checked `Option<uint64>` MUST preserve every payload bit and represent absence independently. Ordinary typed local storage, calls, returns, same-shape equality and exhaustive patterns MUST use the unboxed checked carrier. Other packed sums and existing external boundary restrictions MUST remain unchanged.

#### Scenario: Equal numeric bits are not equal presence
- **WHEN** callers construct None or Some, including zero, a high-bit value or the largest uint64
- **THEN** VM and native preserve the presence and all payload bits through function calls and patterns without reserving a sentinel.

#### Scenario: No carrier escape
- **WHEN** a full-width Option is erased, passed through an unsupported signature or stored in an ordinary shared container
- **THEN** checking rejects the operation rather than coercing the private shape to a scalar, pointer or vector.
