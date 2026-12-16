## ADDED Requirements

### Requirement: Cold dependency of a checked readonly global interface field

Cold initialization MUST track a resolved interface call through a readonly field of an immutable non-hot global when the exact holder and field come from checked direct constructors and the field class proves the declared interface. Normal holder and operand reads MUST precede that dependency. Mutable, aliased, hot and opaque origins MUST NOT supply this proof.

#### Scenario: Only the addressed field supplies its method owner
- **GIVEN** a readonly holder with two interface fields whose implementations have different readiness dependencies
- **WHEN** a cold initializer calls one field's checked method
- **THEN** only that implementation supplies a dependency and a premature read is rejected

#### Scenario: The holder itself must already exist
- **GIVEN** the same readonly field call with a holder or argument that requires initialization
- **WHEN** the call site precedes that initializer
- **THEN** the ordinary holder or argument read is reported before considering the implementation
