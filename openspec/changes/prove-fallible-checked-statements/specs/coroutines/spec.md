## ADDED Requirements

### Requirement: R16 Checked statements in scoped failure proof

Legacy `Task.LaunchFallible` MUST prove calls and writes from the checked executable statement prefix. Source typing and launch-site validation MUST still cover complete source. Resumable proof MUST visit complete checked bodies, preserve its approved-await policy and reject prohibited Global and Index write places even when the target is not an evaluated operand.

#### Scenario: A legacy helper has work after a structural transfer
- **WHEN** the only otherwise unsupported operation appears after a direct return, break, continue or definitively transferring lexical scope
- **THEN** it does not block legacy Fallible proof; operands on the live transfer and potentially taken branches are still checked.

#### Scenario: A prohibited write remains in a resumable body
- **WHEN** a resumable root or helper writes a global or indexed target, including after a return
- **THEN** that source-shaped proof rejects the write even if no standalone target expression would be evaluated.
