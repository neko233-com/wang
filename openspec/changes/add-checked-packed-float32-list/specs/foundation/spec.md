## ADDED Requirements

### Requirement: Checked local packed binary32 lists

An explicitly typed immutable outer local `PackedList<float32>` initialized by `List.NewPackedFloat32(capacity)` SHALL own a zero-length packed list. Its direct immutable local aliases MUST denote the same owner. Only a concrete binary32 list is admitted; generic sequences and raw buffers SHALL retain their existing types and behavior.

#### Scenario: Opt in to dense binary32 elements
- **WHEN** an ordinary synchronous function creates a list with capacity eight and pushes eight values
- **THEN** Len and Capacity both report eight, and the eight four-byte elements occupy consecutive little-endian lanes separate from a four-byte length prefix
- **AND** numeric stores and loads follow Math.Float32ToBits and Math.Float32FromBits, including both zero signs and the existing canonical numeric NaN

#### Scenario: One owner survives growth
- **WHEN** an alias pushes the ninth element
- **THEN** all bindings observe length nine and capacity sixteen, Set through either alias updates the same row, and prior scalar reads remain independent
- **AND** the operands are evaluated once before inspecting or replacing storage, and a refused reservation changes neither count, contents nor capacity

#### Scenario: Finite limits and visibility
- **WHEN** capacity is zero, growth starts at one; subsequent growth doubles up to 536870910 elements
- **THEN** TryPush returns false at the limit or if the required reservation fails, and Get and Set require a signed index in the logical extent
- **AND** construction requires a valid capacity and the existing List and Bytes capabilities; this internal byte storage is not a source-level byte buffer

#### Scenario: No implicit storage conversion
- **WHEN** a user requests another element type or tries to rebind, erase, pass, return, borrow or otherwise expose a packed owner or its aliases
- **THEN** the checker rejects the use before execution; it does not select generic list slots, dynamic boxing or a raw view
