## ADDED Requirements

### Requirement: Windows native deadline-only root drain

A default self-linked Windows x64 MSVC program that submits an ordinary deadline Task MUST drain admitted work at root exit even when it does not retain or join that Task and does not launch any other scheduler work. Programs that emit no task submission MUST NOT link in a drain solely because the timer API exists.

#### Scenario: The timer is the only root ticket

- **GIVEN** a reachable ordinary helper submits `Task.AfterMs(900)`, verifies it is pending, and drops its handle without spawning or resuming a Wang worker
- **WHEN** `main` returns and both the Windows source VM and fresh default self-linked PE run that program
- **THEN** both processes survive the deadline and exit 0 with the same body stdout and no stderr
- **AND** the generated program object includes the timer and root-drain calls, while a control that emits no task submission retains neither.