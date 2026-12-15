## ADDED Requirements

### Requirement: Bounded lexical reborrow of a packed write window

A checked direct `PackedWrite<float32>` MAY lend one smaller or equal window to another immutable `PackedWrite<float32>` in a strictly nested block. Only the child SHALL be active. It names the very same checked owner without an address, extra backing or new type. The parent is restored on child block exit. No deeper chain or cross-call transfer is admitted.

#### Scenario: Bounds relative to the parent
- **WHEN** a direct active write window lends a child with `WriteSpan(start, count)`
- **THEN** both signed int32 operands are evaluated once left to right with the parent still active
- **AND** the range must satisfy `0 <= start <= parent.Len()` and `0 <= count <= parent.Len() - start` before translation to the owner
- **AND** an empty end range is valid and gives the child the same exclusive permissions without a lane read or write

#### Scenario: Temporarily suspend only the parent
- **WHEN** the child is live
- **THEN** only the child may access that owner's borrowed lanes, and neither the parent nor owner aliases may be used
- **AND** exit, including a loop jump or early return, ends the child and restores the enclosing loan where still in scope; a distinct owner's current loan is unaffected

#### Scenario: Reject unsupported widening or escape
- **WHEN** attempting a same-block, nested-again, inactive, non-write or unproved parent, or an escaping child
- **THEN** the checker rejects it rather than constructing a view value, upgrading authority or retaining a pointer
