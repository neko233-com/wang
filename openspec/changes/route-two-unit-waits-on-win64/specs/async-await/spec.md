## ADDED Requirements

### Requirement: Route private Win64 Unit outcomes by checked PC without spilling a terminal tag

The isolated Win64 backend SHALL authenticate the exact single or linear paired route and pass each Unit outcome through the existing callback argument. It SHALL NOT overwrite ordinary spill data, call a blocking Join, or treat a release-only callback as a target terminal.

#### Scenario: Two sites capture the same Task

- **WHEN** slots 0 and 1 both reference one registered Task
- **THEN** each site receives one independent delivery at its own PC and the frame releases exactly once

#### Scenario: The second wait is cancelled

- **WHEN** a waiter is cancelled after rearming on the second target
- **THEN** no second body runs, the registered target remains independent, and initialized resources drain through the existing release path

#### Scenario: Invalid route or receipt

- **WHEN** a caller supplies an unregistered Task, unsupported slot matrix, altered selector or edge, invalid PC, replay, dependency cycle or nonterminal delivery
- **THEN** it cannot run a Unit body with a fabricated outcome

#### Scenario: Distinct control domains

- **WHEN** the target completes, is cancelled or fails
- **THEN** the private Unit control is 3, 4 or 5 respectively; all twelve spill words remain intact, release uses 2, legacy Join keeps its Boolean and signed-child transport keeps its own lanes
