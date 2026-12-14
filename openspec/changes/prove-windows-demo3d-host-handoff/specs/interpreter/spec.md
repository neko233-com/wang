## ADDED Requirements

### Requirement: R17-windows-consumer-demo3d-handoff — Isolated checked gameplay handoff

The serial Windows Demo3D host MUST keep its live engine and session while preparing a separate candidate with existing Embed APIs. It MUST publish only after validating restored data and an actual frame. Handles MUST remain engine-local. This proof is limited to the trusted pinned scratch program and does not cover production deployment or same-VM hot replacement.

#### Scenario: A new archive executes changed gameplay without losing a live game

- **WHEN** the running v1 template rejects a malformed archive, a different-schema archive and a structurally valid candidate restoring the wrong x position
- **THEN** the old engine and live session still supply the correct checkpoint and next frame
- **AND** a compatible v2 begins at identical gameplay state and its revised orbit behavior matches the corresponding independent real v1 control at binary64 lane precision
