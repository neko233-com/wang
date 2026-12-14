## ADDED Requirements

### Requirement: A checked conditional continuation resumes one lexical arm

An explicitly resumable Wang Task MAY contain one top-level suspending if/else with a leading checked captured-Task join await in each arm and an immediate checked top-level convergence await. The condition SHALL execute once, and only the selected arm SHALL register and resume. Arm locals SHALL be cleaned before the convergence PC; only the checked initialized outer spill mask SHALL cross the arm boundary. The existing Task scope, ticket and cancellation ownership SHALL be reused.

#### Scenario: The selected arm and convergence are independently pending

- **WHEN** the condition chooses one captured Task target and that target or the later convergence target is pending
- **THEN** the frame SHALL wait without owning a worker; the other arm SHALL neither register nor execute.

#### Scenario: Inherited cancellation wins in an arm

- **WHEN** a parent cancellation wins while a selected arm is dormant or before rearming the convergence PC
- **THEN** the runtime SHALL release the frame and its initialized spills through the existing scoped terminal transition without waking or cancelling either arm's targets.

#### Scenario: Unproven control flow

- **WHEN** a suspending branch lacks an else or immediate convergence, adds an unsupported nested await, or leaves the lexical region via an unproven edge
- **THEN** ordinary Wang checking SHALL reject it rather than retry a stage or fall back to synchronous Join.
