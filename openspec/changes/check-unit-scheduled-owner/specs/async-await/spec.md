## ADDED Requirements

### Requirement: A scheduled Unit start must distinguish the actual parent from its captured target

The isolated implementation SHALL admit the bounded short-circuit schedule only with a proved direct root binding and one authenticated ordinary parent callback. The parent MUST own its discarded child until drain. Capturing the held Task SHALL NOT transfer ownership of that Task.

#### Scenario: The direct observer finishes before the parent is admitted

- **WHEN** the checked first run has completed and its target joins have been observed
- **THEN** only a distinct held task acknowledged on its private gate SHALL be forwarded in the alternate slot of the ordinary callback.
- **AND** both starts SHALL retain their own expression identities and execution contexts.

#### Scenario: The inherited child parks on the independent task

- **WHEN** parent cancellation wins before that target is released
- **THEN** the parent SHALL drain the child without another delivered score or a successful parent Join.
- **AND** the root SHALL observe the independent task still pending, release its gate and join it successfully.

#### Scenario: An untrusted path attempts to acquire the parent role

- **WHEN** the launch kind, reference, checked capture order, root barriers, parent entry, actual job or one-use authority is absent or substituted
- **THEN** the implementation SHALL refuse that launch rather than falling back to a normal call or an unowned child.
