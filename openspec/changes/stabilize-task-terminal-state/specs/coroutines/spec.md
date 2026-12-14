## ADDED Requirements

### Requirement: R10-task-terminal-state — Stable task cancellation and result

Task completion MUST record the cancellation result once. A late request or late shared-token cancellation MUST NOT change a terminal Task result. Task.Cancel MUST request cancellation of only the running handle, and return false if it has already finished or already has a cancellation request. CancellationToken.Cancel MAY still request cancellation of every bound running task. Task.IsCompleted MUST be false for a terminal cancelled task.

#### Scenario: Late request does not rewrite success
- **GIVEN** a task has joined successfully
- **WHEN** its handle and its shared token are cancelled
- **THEN** Task.Cancel returns false and all later Join and status calls report the original success

#### Scenario: A task cancellation does not cancel its peers
- **GIVEN** two running tasks use the same token
- **WHEN** one handle is cancelled twice
- **THEN** the first request is accepted, the second is rejected, and its token and peer are not cancelled
