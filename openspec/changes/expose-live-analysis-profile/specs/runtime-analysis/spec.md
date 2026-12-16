## ADDED Requirements

### Requirement: Live interpreter analysis exposes completed profiler samples

A live interpreter analysis snapshot SHALL expose completed samples from its current VM-owned profiler, using the existing profile row schema and sample policy. It SHALL NOT claim timing for invocations that have not returned or attribute rows from a previous or unrelated run.

#### Scenario: Analysis observes an active nested call

- **WHEN** one checked helper has completed and another is still active
- **THEN** the live stack SHALL show the currently executing calls, and the profile SHALL include the completed helper without inventing samples for the active calls

#### Scenario: Analysis retains a finished report

- **WHEN** execution finishes or a snapshot races with terminal publication
- **THEN** the final report SHALL remain available without being overwritten by an older live sample or a fresh profiler bound before another run begins
