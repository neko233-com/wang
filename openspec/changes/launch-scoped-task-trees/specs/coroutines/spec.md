## ADDED Requirements

### Requirement: R11-scoped-task-trees — Explicit structured task completion

`Task.LaunchScoped` MUST attach the new task to its caller if the caller has a task handle, and start a root otherwise. The worker MUST be a named synchronous non-generic Wang function returning `void` with matching arguments (at most four). Existing launch APIs MUST remain unlinked. A linked parent MUST NOT become terminal before its body and all linked descendants are terminal.

#### Scenario: Descendants outlive their immediate callers
- **GIVEN** a root body starts a linked child that starts a linked grandchild
- **WHEN** the root and child bodies return while the grandchild is blocked
- **THEN** the root remains non-terminal until the grandchild completes and its effects are visible after a successful Join

### Requirement: R12-scoped-task-cancellation — Tree cancellation and cyclic join

A live ancestor's cancellation request MUST reach descendants at cooperative checkpoints. A cancelled descendant MUST make the ancestor's terminal `Join` and `IsCompleted` false without requesting cancellation of remaining siblings. A task joining itself or a linked ancestor MUST get false without waiting or changing the target state.

#### Scenario: Scoped cancellation does not spread sideways
- **GIVEN** two linked sibling tasks under one root
- **WHEN** one sibling is cancelled while the other completes
- **THEN** the root joins unsuccessfully but the other sibling completes normally

#### Scenario: Join within the target's own tree
- **GIVEN** a linked child holds its ancestor's handle
- **WHEN** the child joins the ancestor
- **THEN** the call immediately returns false without cancelling the child or ancestor
