## ADDED Requirements

### Requirement: Publication between empty while conditions

The restartable VM entry MUST check for a pending replacement before reevaluating a checked empty-body while condition, after cancellation has been checked. It MUST NOT interrupt the previous condition.

#### Scenario: A finite request completes and the loop repeats
- **WHEN** a checked root while condition completes with true, its body has no executable statements, and the next condition would be evaluated
- **THEN** after the cancellation check the VM attempts the same publication as at an ordinary root statement boundary
- **AND** a compatible replacement restarts the entry with the completed request's hot state; rejection leaves the old loop ready for the next request

#### Scenario: No additional statement boundary is due
- **WHEN** the while statement is first entered, its condition returns false, or its body is nonempty
- **THEN** the VM retains its existing publication points without an extra attempt

#### Scenario: The loop is not in the restartable root
- **WHEN** a named host call, nested request or initializer iterates an empty while body
- **THEN** this loop MUST NOT consume a queued replacement
