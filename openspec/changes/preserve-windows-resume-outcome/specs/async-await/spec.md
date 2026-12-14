## ADDED Requirements

### Requirement: Preserve Windows resume causes until the checked Join callback

The default Windows x64 PE scheduler SHALL keep the exact frozen terminal status or refused cycle on its existing continuation ticket. Only the checked Join callback SHALL convert Completed to true and the other delivered causes to false.

#### Scenario: Ready and dormant registration converge

- **WHEN** a target completes before registration or after the observer parks
- **THEN** the same Completed, Cancelled or Failed cause is passed through its ready ticket, and each ticket invokes the checked callback at most once

#### Scenario: Final child determines publication

- **WHEN** the target returns while a child remains live
- **THEN** no terminal observation is queued until the child drains and failure wins over concurrent cancellation

#### Scenario: The target is an ancestor

- **WHEN** a continuation requests a dependency on its pending ancestor
- **THEN** the observer receives a distinct refused-cycle cause without parking or modifying the ancestor's outcome

#### Scenario: A waiter stops before the pending target

- **WHEN** its own cancellation is observed while registering or dispatching the waiter
- **THEN** the body is suppressed and the target is not labelled cancelled by the observer

#### Scenario: No delivery may be replayed as a Join

- **WHEN** a delivery has already been consumed, is still waiting, or is a prologue at a Join PC
- **THEN** the worker rejects it without invoking the Join body or reusing a previous result
