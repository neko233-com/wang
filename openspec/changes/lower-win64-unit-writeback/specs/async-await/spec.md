## ADDED Requirements

### Requirement: Commit only a proved Unit accumulator

The opt-in Win64 lowering SHALL update at most one checked mutable scalar on successful range transitions while keeping capture and ownership epochs immutable.

#### Scenario: A break after several narrow updates

- **WHEN** the uint8 guard succeeds after the checked arithmetic prefix
- **THEN** the normalized value at the break reaches convergence once, without an increment or suffix write

#### Scenario: A three-capture signed sum

- **WHEN** a checked int32 iteration repeats or breaks
- **THEN** only the signed root sum is written back, without a synthesized fourth capture or owner release

#### Scenario: Abort before commit

- **WHEN** the helper faults, cancellation wins before rearm, or a changed owner, counter, mask or noncanonical value is refused
- **THEN** no new delivery occurs and the release arm sees the prior committed epoch

#### Scenario: Invalid private tuple

- **WHEN** a writable shape lacks its checked break permission or carries a mismatched width or reserved code
- **THEN** admission fails without taking ownership and the original read-only range is not widened
