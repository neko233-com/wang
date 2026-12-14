## ADDED Requirements

### Requirement: Preserve lexical ownership across nested Unit decisions

Private opt-in Win64 lowering SHALL restore only the bindings authorized at the resumed lexical scope and keep root captures alive through both joins.

#### Scenario: Nested true and false arms

- **WHEN** either inner arm returns to the enclosing true region
- **THEN** the enclosing scalar bindings remain available at PC5 and retire before PC7, restoring the original root values without a second owner drop

#### Scenario: Outer fallback

- **WHEN** the outer predicate selects the fallback
- **THEN** the inner condition and middle dependency are not dispatched, and the root join still uses the original spill identity

#### Scenario: Fault or invalid transfer

- **WHEN** a predicate or lexical helper fails, cancellation wins, or an invalid transition or stale epoch is offered
- **THEN** no unauthorized waiter is installed and each actually initialized owner is released once
