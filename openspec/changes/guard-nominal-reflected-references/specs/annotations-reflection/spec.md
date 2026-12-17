## ADDED Requirements

### Requirement: Reflected stores preserve ordinary nominal references

A VM reflected write to an ordinary direct class or interface reference
field SHALL validate the actual value before taking a mutable object
borrow. A class field requires that exact checked concrete class. An
interface field requires a concrete class declared to implement that
exact interface. No default, name-only match or coercion is permitted.

#### Scenario: Refusing unrelated values does not change the field

- **GIVEN** an initialized reference field and a checked reflected write
- **WHEN** a dynamic selector or erased receiver supplies a nonobject, a
  different class with the same display name, or an unrelated implementation
- **THEN** the write fails and the previous reference remains unchanged
- **AND** the same check applies to the source VM and a rechecked ABI 2 program

#### Scenario: Checked references preserve existing behavior

- **GIVEN** an exact class instance or an instance with the checked interface
- **WHEN** a valid typed literal field store runs
- **THEN** the ordinary VM and Win64 native path preserve the reference
- **AND** a native fallback without the exact typed field plan cannot write
  a nominal reference slot
