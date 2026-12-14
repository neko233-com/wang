## ADDED Requirements

### Requirement: Checked scoped assertion exits

A checked `Task.LaunchFallible` worker MUST evaluate `Assert`, `AssertEq`, and `AssertNe` operands once, left to right. The VM and Cranelift MUST report the first failure once and take the existing scoped failure edge with supported cleanup.

#### Scenario: Checked assertion failure

- **WHEN** a checked opted-in task or its synchronous helper observes a failed assertion
- **THEN** the failed assertion stops later execution, cleans up, makes Join return false with IsFailed true, and leaves the parent and siblings running.

#### Scenario: Operand failure first

- **WHEN** the left assertion operand encounters its own checked failure
- **THEN** only that failure is reported; neither the right operand nor the assertion's failure is executed.

#### Scenario: Unsupported resumable assertion

- **WHEN** a resumable tail or its helper contains an assertion
- **THEN** closure validation still rejects the unproven resumable path.

#### Scenario: Ordinary assertion

- **WHEN** an assertion fails outside an opted-in task or inside an ordinary native test
- **THEN** ordinary failure and native test reporting are unchanged.
