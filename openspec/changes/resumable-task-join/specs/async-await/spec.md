## ADDED Requirements

### Requirement: Opt-in bounded resumable Task join

The experimental Task launch SHALL accept a named async Wang worker whose first instruction binds one checked Task join await. Captures SHALL fit the guarded four-slot frame. The checked instruction SHALL receive the awaited task's terminal success as a Bool, not evaluate a join again. Ordinary launch, calls and awaits SHALL not change meaning.

#### Scenario: Terminal target enables a dormant continuation

- **WHEN** the experimental launch awaits a pending task
- **THEN** it SHALL acquire no worker until the target is terminal, and execute its continuation once with the target's terminal success or false on failure or cancellation

#### Scenario: Direct cancellation wins while dormant

- **WHEN** direct cancellation claims a dormant frame before readiness
- **THEN** the continuation SHALL not execute, captures SHALL release exactly once, and the task SHALL publish cancellation only after cleanup

#### Scenario: Unsupported continuation

- **WHEN** a launch uses an unproved capture or body, or is built for an unsupported runtime
- **THEN** the checker or target build SHALL reject the launch explicitly instead of falling back to a blocking task
