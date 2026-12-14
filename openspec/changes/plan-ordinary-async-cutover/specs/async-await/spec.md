## ADDED Requirements

### Requirement: Ordinary async cutover gate

The public default SHALL switch as a single migration only after the existing caller inventory has equivalent checked behavior on Windows. The target SHALL have one ordinary async launch operation, typed task-only await and no implicit blocking fallback. This proposal MUST NOT activate the isolated compiler by itself.

#### Scenario: Source matches the ledger but runtime behavior is unproved

- **WHEN** all 29 source fixtures can be checked but a channel handoff, dropped observer, resumed-parent fork or ancestor-cycle guard still lacks equivalent execution evidence
- **THEN** the default migration SHALL remain blocked and the existing evidence SHALL be retained

#### Scenario: Switching tools or rolling back

- **WHEN** a loader receives a missing, unknown or incompatible semantic archive version
- **THEN** it SHALL reject the archive before installation without reinterpreting it or disturbing the active project
- **AND** rollback SHALL restore a matching source, compiler, runtime and archive generation, not transfer active frames
