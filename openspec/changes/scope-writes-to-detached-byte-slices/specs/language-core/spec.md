## ADDED Requirements

### Requirement: Scope writes to a detached Slice binding

`Bytes.WithWriteWindow` MUST accept a still-unexposed local bound directly from resolved concrete `byte[].Slice(int32, int32)`. The copy may have length zero. Exposure by an alias or either bound MUST revoke eligibility; assignment MUST NOT establish this fact. A Slice destination MUST NOT gain read-window, growth, or TCP-send authority. Source ownership and range checks MUST remain unchanged.

#### Scenario: Edit the copied bytes without touching the source

- **WHEN** a concrete byte slice is copied from a buffer with a live view and a scoped writer edits the unaliased copy
- **THEN** both sets of bounds execute once in source order, only the copied bytes change, and an empty copy can have a zero-length window.

#### Scenario: A copied or borrowed view is not general allocation authority

- **WHEN** a copy is exposed before the write window starts, replaced by assignment, or is not a direct concrete Slice binding
- **THEN** the write-window owner is rejected. The Slice proof also does not permit a read window, TCP send window, or growth.

#### Scenario: A bad copy range stops before the writer

- **WHEN** a directly bound Slice uses an out-of-range interval
- **THEN** the Slice fails before the writer runs.

#### Scenario: A valid copy with a bad write range does not enter its writer

- **WHEN** the Slice succeeds and the write-window bounds evaluate to a range that oversteps the copy
- **THEN** the bounds run exactly once in order, the range check fails at the call, and neither the writer body nor the caller continuation runs.
