## ADDED Requirements

### Requirement: Resumable forks reuse existing Task scope ownership

Launching a resumable task from a handled task SHALL attach the child to its existing scope. Scope terminal status SHALL not publish until all descendants have published terminal completion after cleanup. Top-level and detached thread callers SHALL continue to start a root.

#### Scenario: Parent or inherited token cancels a dormant descendant

- **WHEN** a parent is directly cancelled or an ancestor's bound token is cancelled while a resumable descendant waits on an unrelated target
- **THEN** the descendant SHALL be claimed for cleanup without waiting for that target. Queued delivery SHALL see cancellation, readiness SHALL not run the body after cancellation wins, and the target itself SHALL not be cancelled as a side effect.

#### Scenario: A nested continuation fails

- **WHEN** a checked child panic propagates to completion of an ancestor scope
- **THEN** it SHALL preserve existing failed versus cancelled precedence, not interrupt unrelated siblings, and publish after the full scope has drained.

#### Scenario: Checked join targets an ancestor

- **WHEN** the captured Task belongs to the waiter's parent chain
- **THEN** the join SHALL deliver false without registering a wait or cancelling the ancestor.
