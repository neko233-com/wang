## ADDED Requirements

### Requirement: Keep a byte owner's authority across a copying Slice

A resolved local `byte[].Slice(start, end)` with checked int32 bounds and a concrete byte[] result MUST preserve existing owner eligibility for scoped windows and growth. Both bounds MUST be checked in order, retaining every exposure. The copy MUST NOT gain eligibility, restore lost ownership, or relax the direct `Bytes.New` growth rule.

#### Scenario: An independent snapshot survives growth

- **WHEN** a fresh local is sliced, the copy is viewed, and the original is read through a scoped window, patched through a write window and grown
- **THEN** the bounds run once in order, the snapshot keeps its old bytes, and writes through its view do not affect the original.

#### Scenario: Either bound can expose the owner

- **WHEN** a bound passes a local to an ordinary helper, including when the receiver has already been exposed
- **THEN** the local loses eligibility. Checking still accounts for the other bound, and later growth is rejected at the affected owner.

#### Scenario: A copy is neither authority nor a reset

- **WHEN** the owner was aliased on a reaching path, passed to a user-defined Slice, or exposed to a raw view
- **THEN** a later copying Slice does not restore permission. An independently copied result is also not a fresh window or growth origin.
