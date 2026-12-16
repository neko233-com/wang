## ADDED Requirements

### Requirement: Checked ordinary task scalar assertion failure

A named worker at an already eligible checked `Task.Launch` or `Task.LaunchScoped` site MAY use
resolved `AssertEq` or `AssertNe` when both operands have the same concrete `bool`, signed integer
or unsigned integer type and pass the existing closed scalar operand proof. The VM and default
self-linked Win64 executor MUST use the original checked assertion plan for those operands.

#### Scenario: Checked scalar assertion evaluates its operands in order

- **WHEN** an admitted worker reaches a scalar equality or inequality assertion
- **THEN** the operands execute once, left to right; a checked failure in the left operand skips the right operand and the assertion comparison

#### Scenario: The observer sees Failed after cleanup

- **WHEN** the admitted assertion fails in either executor
- **THEN** the worker reports its first failure once, skips subsequent work, and releases initialized owners before publishing Failed
- **AND** `Join` returns false, `IsFailed` returns true, and linked completion accounts for the failure under the existing scope rules

#### Scenario: Unproved comparison retains the existing behavior

- **WHEN** a comparison uses mixed types, different widths, float or erased operands, or an unproved operand, cleanup or launch path
- **THEN** the comparison does not grant checked-leaf recovery; behavior outside the proven route is unchanged
