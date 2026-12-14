## ADDED Requirements

### Requirement: Private readonly generic class instances

Direct local construction of a one-slot readonly generic class MUST
produce a checked nominal instance keyed by qualified declaration and
the field's concrete type. Fields and direct getters MUST use that type
on both backends; unsupported class shapes and escapes MUST fail checking.

#### Scenario: The concrete float getter is callable directly
- **WHEN** a supported Holder is constructed from 1.25 and its getter prints without contextual conversion
- **THEN** both VM and native output 1.25 and the getter uses its private concrete float ABI

#### Scenario: A concrete int getter cannot produce a bool
- **WHEN** an int32 instance's getter is assigned to bool
- **THEN** checking rejects the assignment, with no erased alternative
