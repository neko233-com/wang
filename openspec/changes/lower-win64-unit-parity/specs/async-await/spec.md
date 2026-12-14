## ADDED Requirements

### Requirement: Alternate two Unit waits on one counted ticket

The opt-in Win64 backend SHALL accept a checked four-trip parity operand only as a direct, unguarded, four-Task counted range with a single signed int32 accumulator.

#### Scenario: Even and odd epochs

- **WHEN** the four loop waits run
- **THEN** the one ticket targets left, right, left and right in order, including when the next target is already terminal
- **AND** only the final natural exit can observe the fourth Task

#### Scenario: Unselected completion or cancelled wait

- **WHEN** only the unselected target becomes terminal or the waiter itself is cancelled
- **THEN** no losing delivery occurs and the other Tasks retain their original status

#### Scenario: Mismatched route or epoch

- **WHEN** an alias, noncanonical schedule, wrong capture or invalid count is supplied
- **THEN** registration is refused without transferring ownership
- **AND** an invalid in-flight step cannot commit a provisional sum or rearm

#### Scenario: Prior guarded profile

- **WHEN** a nonalternating signed root requests a write
- **THEN** the original three-capture and guarded-break requirements remain mandatory
