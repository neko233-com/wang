## ADDED Requirements

### Requirement: VM frame storage at explicit End

The VM MUST mark a frame dead before detaching all its slots, drop them outside the frame and slot borrows, and leave capacity zero when `End()` returns, even if other handles retain the frame descriptor. Ending an empty or ended frame MUST be harmless. This is a frame-local release, not a bound on destructor latency, process memory, or allocations per slot.

#### Scenario: Live frame alias and mixed ownership
- **WHEN** an alias ends a grown frame holding one otherwise unowned acyclic value and one externally owned value
- **THEN** the first value loses its last owner, the second loses only the frame's share, and both frame handles observe length zero and no retained slot capacity

#### Scenario: Growth and independent lifetimes
- **WHEN** an integer frame grows through multiple capacity increases and is ended twice inside another live frame
- **THEN** the earliest slot remains readable until the first End, the second End does not reactivate the frame, and the outer frame and its slots stay intact

#### Scenario: Ended local frame
- **WHEN** an ordinary checked program directly reads an ended slot or allocates in the ended frame
- **THEN** the existing E_ARENA_ENDED diagnostic still rejects the operation before execution
