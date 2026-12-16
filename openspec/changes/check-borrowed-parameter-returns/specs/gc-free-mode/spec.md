## ADDED Requirements

### Requirement: Tracked parameter borrow at returns
With `--ownership`, a return MUST report `E_BORROW_ESCAPE` if transparent local value flow, projections or recognized built-ins show it may retain a tracked parameter or method receiver reference. Scalar reads and independently owned copies are not escapes. Default checking and execution MUST remain unchanged.

#### Scenario: Local alias follows a possible input path
- **WHEN** a possibly returned local preserves a tracked reference through assignment, branch or loop
- **THEN** opt-in checking reports the return value span and default checking adds no borrow diagnostic.

#### Scenario: Shared view and independent copy
- **WHEN** a function returns a Bytes.View or MemView.Sub derived from a tracked input
- **THEN** opt-in checking rejects that return but allows returning a Bytes.Slice copy.

#### Scenario: Returning scalar data
- **WHEN** a method returns an integer field of its borrowed receiver
- **THEN** the scalar return is accepted.

#### Scenario: Ownership of a removed slot is not ownership of its reference

- **WHEN** a checked ordinary queue Pop/Dequeue or mutable map Remove returns an element whose declared type can reference a borrowed receiver's storage
- **THEN** the removed value carries the same borrow as a non-removing Peek/Get, even across local aliases, erasure, further projections, returns and retaining stores; the read-only check rejects writes to the derived view independently of the receiver mutation check.
- Independent owned storage and scalar copies do not acquire such a borrow, and a user method with the same spelling is not a built-in projection. Default checking and execution are unchanged.
