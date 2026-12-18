## ADDED Requirements

### Requirement: Explicit packed optional class field

An ordinary non-generic class MAY store exactly Option<int32> in a declared field.
Its explicit constructor SHALL supply that field, including an explicit checked None for absence.
A typed read or assignment SHALL preserve the complete checked Option tag and signed payload.
Reflection SHALL NOT default or overwrite the slot, including late-bound or erased field writes.

#### Scenario: Store a present zero independently of absence

- **GIVEN** two normally constructed class instances with a checked Some(0) field and a checked None field
- **WHEN** their fields are read in another function before and after a typed assignment through a class alias
- **THEN** the exact tag and Int32 value are preserved on the same instance, while the other instance and adjacent fields remain unchanged

#### Scenario: Preserve the same checked storage after recheck

- **GIVEN** a normal ABI 2 package containing the same explicit ordinary class source
- **WHEN** the archive is reopened and run without its original checked graph
- **THEN** the new instances SHALL obey the same typed field semantics; the archive MUST NOT be treated as a snapshot of live object state

#### Scenario: Refuse a reflective mutation or implicit default

- **GIVEN** a checked class with an explicit Option field
- **WHEN** a program asks reflection to default it or tries to write that field by a literal, dynamic or erased route
- **THEN** the route SHALL refuse rather than materialize an untyped nil or bypass the declared field layout

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** This requirement SHALL NOT grant Option storage to value records, direct globals, generic fields, unrelated containers or external ABI.
