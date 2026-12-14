## ADDED Requirements

### Requirement: Private named int32 payload enums

A same-module value enum with explicit parenthesized unit and int32 cases SHALL retain its nominal declaration identity in constructors, matching, and ordinary private synchronous locals, calls and returns. Checked match SHALL test a declared case before binding its payload; only unguarded cases add exhaustiveness coverage. Other enum declarations, Option and Result SHALL keep their own identity.

#### Scenario: Private motion transition

- **WHEN** ordinary local values transition through an idle case and a moving case with an int32 payload
- **THEN** source, rechecked archive and default Windows PE preserve zero versus the unit case, int32 sign, lazy guard order and selected result.

#### Scenario: Scope and nominal type refusal

- **WHEN** code uses an identically shaped other enum, erases or stores a payload enum in a container, exposes it to a task or host, or omits a declared case without a wildcard
- **THEN** checking refuses the unsupported use; a guarded case does not establish coverage.
