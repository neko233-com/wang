## ADDED Requirements

### Requirement: Proven standalone Win64 scalar loop body calls

A verified scalar loop MAY call a same-module checked leaf only from its body, with exact ABI and an acyclic nontrapping scalar graph without calls or storage effects. Cancellation MUST still poll at body entry. Calls in guards, bounds or outside the body, and unproved targets, MUST retain the existing structured path.

#### Scenario: The selected leaf executes inside the verified loop body
- **GIVEN** a verified scalar loop calls an arithmetic leaf only on a selected body branch
- **WHEN** the standalone Win64 compiler admits the shared graph
- **THEN** its real leaf call follows the body-entry poll and is skipped on exhausted or continuing edges

#### Scenario: Unproved call sites and targets retain structured compilation
- **GIVEN** a checked call before body entry or targeting a leaf with an effect, another call, or a possible division trap
- **WHEN** the compiler considers the shared graph
- **THEN** it keeps the existing structured path rather than rejecting the source or emitting an unsupported graph
