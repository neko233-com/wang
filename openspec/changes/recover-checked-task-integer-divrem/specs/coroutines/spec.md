## ADDED Requirements

### Requirement: Checked ordinary task integer division and remainder

An already eligible checked `Task.Launch` or `Task.LaunchScoped` site MAY use `/` and `%` in its
closed worker/helper graph when both operands and the result have the same concrete `int64`
or `uint64` type. The VM and default self-linked Win64 executor MUST use the existing arithmetic
and checked failure rules, without changing task linkage.

#### Scenario: Zero divisor stops the checked worker

- **WHEN** both admitted operands complete, once each in left-to-right order, and the divisor is zero
- **THEN** the worker reports the existing numeric failure once and skips subsequent work, including later arguments of a surrounding call
- **AND** initialized owners are released before Failed is published; `Join` returns false and `IsFailed` returns true

#### Scenario: Nonzero divisor keeps the existing result

- **WHEN** the admitted divisor is nonzero
- **THEN** the existing signed or unsigned result is preserved, including the signed minimum-value repair

#### Scenario: Unproved operation does not gain recovery

- **WHEN** an operand or result has an unsupported type, or the expression, cleanup, or launch falls outside the existing proof
- **THEN** the operation does not grant checked-leaf recovery and behavior outside the proven route is unchanged
