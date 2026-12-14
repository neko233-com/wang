## ADDED Requirements

### Requirement: Windows ordinary Task accepted invocation witness

The private Windows witness MUST verify ordered typed arguments for an ordinary named synchronous Task. A scalar argument's side effect MUST occur exactly once, before worker entry. The admitted worker MUST receive exactly one claim to a supported Arc capture from either a local alias or a fresh owned call.

#### Scenario: Mixed scalar and Arc launch arguments

- **GIVEN** an ordinary checked worker with scalar parameters around an Arc capture and a channel gate
- **WHEN** the same checked program runs in the Windows VM and default self-linked PE
- **THEN** ordered operand effects agree, a retained caller owner sees exactly one additional worker claim, and a fresh capture has only the worker claim
- **AND** after Join the retained caller owner remains usable with its original count; this witness does not claim behavior on rejection, unwinding, or Task record release.