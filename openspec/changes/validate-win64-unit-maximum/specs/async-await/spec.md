## ADDED Requirements

### Requirement: Authenticate the single-capture eight-site Unit sequence on Win64

The gated backend SHALL distinguish the eight-site sequence from a one-site Unit wait despite the shared selector, retain all twelve scalar spill positions and require the registered slot-zero Task at every PC.

#### Scenario: Full sequence

- **WHEN** an observer visits all eight sites on the same completed, cancelled or failed target
- **THEN** each PC consumes its own observation, including the last PC when every scalar spill is live, and release executes once

#### Scenario: Independent cancellation

- **WHEN** PC1 is dormant and the observer is cancelled before target completion
- **THEN** no worker is leased for that wait, the body never executes, the independent target stays live and the observer is released once

#### Scenario: Invalid admission or rearm

- **WHEN** a spare capture is populated, the width or graph disagrees with the single Task, or a callback requests an undeclared edge
- **THEN** the registration is refused before ownership transfers or the invalid step ends the admitted observer in failure without jumping to another body
