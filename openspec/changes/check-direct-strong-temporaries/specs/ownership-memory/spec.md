## ADDED Requirements

### Requirement: Ordinary observers retain temporary strong arguments only through the call

A checked synchronous Wang direct call or resolved extension with a proved
non-retaining scalar body MUST keep each admitted integer Rc/Arc constructor
or local clone alive through invocation and release its ownership once on
return. Receiver zero and explicit operands MUST evaluate in source order.

#### Scenario: Mixed borrowing and temporary ownership
- **WHEN** fresh and named arguments reach a proved observer
- **THEN** only completed fresh positions acquire cleanup and named owners keep their prior lifetimes.

#### Scenario: Later operand exits through a recoverable edge
- **WHEN** an argument triggers a checked recoverable exit before invocation
- **THEN** only already initialized temporaries retire and the call does not proceed.

#### Scenario: No proof for an escaping or opaque call
- **WHEN** the target or a strong argument is outside the proved observer contract
- **THEN** no new cleanup is authorized and Result.Try retains its previous eligibility and rejection rules.
