## ADDED Requirements

### Requirement: R7 Win64 frame backing lifetime

On the self-linked Win64 backend a live integer Arena SHALL own at most one
current slot backing outside an in-progress growth. Growth MUST validate the
new capacity and byte size, preserve existing slot values, and return the old
array to its actual allocator. End or final owner drop MUST return any current
array once; a surviving reference MUST NOT keep that array live or access it.

#### Scenario: Growth with an earlier live reference
- **WHEN** the 33rd and 65th values are allocated with the first reference live
- **THEN** the first value is unchanged and both obsolete arrays have been returned.

#### Scenario: Rejected growth
- **WHEN** capacity arithmetic or allocation rejects growth
- **THEN** no new value is committed and existing references remain readable.

#### Scenario: End and implicit release
- **WHEN** End runs twice or the last owner leaves without End
- **THEN** no slot backing remains, stale Get is refused, and another frame is unaffected.

#### Scenario: Repeated steady workload
- **WHEN** equal-size frames are grown and retired repeatedly
- **THEN** outstanding backing bytes return to zero after each frame and the
  allocator-level peak does not increase with the number of repetitions.
