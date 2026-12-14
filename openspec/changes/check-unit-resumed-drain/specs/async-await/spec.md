## ADDED Requirements

### Requirement: A resumed Unit launch retains the active scope through nested drain

The isolated compiler SHALL bind a scoped callback's direct Unit start and its Ready-only nested start to one authenticated entry and one exclusive announcement. The runtimes MUST consume the live job's admission once, link the child before announcing and drain every descendant before root exit.

#### Scenario: Parent receives Ready

- **WHEN** the parent receives its own PC1 Ready delivery and starts the child on the captured independent target
- **THEN** the single announcement SHALL follow child admission and the root SHALL wait for the nested frame after the independent gate opens.

#### Scenario: No authenticated publisher

- **WHEN** a submission fails before the required signal or a delivery lacks the matching frame and PC
- **THEN** the implementation MUST reject the operation without a fake success, orphan or stranded receiver and MUST NOT close an unrelated channel.

#### Scenario: A control or cached edge is substituted

- **WHEN** a caller, worker reference, operand, wait, storage shape, terminal projection or channel role differs from the checked protocol
- **THEN** source, cold admission or execution SHALL reject the mismatch before using the unproved edge. A one-site leaf MUST NOT acquire standalone eight-site launch authority.
