## ADDED Requirements

### Requirement: Publish two checked native observers without retracting the first

An opt-in Win64 scope SHALL publish its Ready-only branch and independent linked sibling in source order on their fresh two-slot transport. Each successful publication SHALL commit a real observer exactly once.

#### Scenario: Failure after the first publication

- **WHEN** the second launch or its publication fails
- **THEN** closing the transport wakes the second receiver and preserves the first committed observation, even if buffered

#### Scenario: Nested failure

- **WHEN** a registered leaf panics while the sibling is waiting
- **THEN** its branch fails without cancellation and the owning scope fails only after draining its unaffected sibling

#### Scenario: Rejected and admitted work

- **WHEN** registration fails before a handle exists or capacity yields a real Failed task
- **THEN** only the latter can be published and only uncommitted registrations can be revoked by sender cleanup

#### Scenario: Driver exits early

- **WHEN** either receive is missing or an assertion fails before releasing either exclusive gate
- **THEN** only the proved unreleased gates close, no success value is synthesized, and the original failure is preserved
