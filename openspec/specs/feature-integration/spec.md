# Feature integration

## Purpose
Coordinate parallel Wang feature snapshots without publishing them.

## Requirements

### Requirement: Feature PR integration
The Wang integration helper MUST accept only explicitly selected, locally pinned `feat/*` snapshots from this repository. It MUST never target main, overwrite a branch, change repository settings, or waive review or status requirements.

#### Scenario: Independent lanes
- **WHEN** a selected snapshot is published and GitHub reports it clean, with no outstanding blocks
- **THEN** open or reuse its owned PR against `feat/integration`, submit a head-pinned merge and record the actual PR and merge commit

#### Scenario: Concurrent update or blocked review
- **WHEN** the source SHA has changed, a check or review blocks the change or the head is incompatible
- **THEN** stop that integration without modifying main or deleting any branch
