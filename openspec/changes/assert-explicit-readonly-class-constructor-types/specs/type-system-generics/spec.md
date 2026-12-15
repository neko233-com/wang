## ADDED Requirements

### Requirement: Explicit scalar tuple assertions on readonly generic class constructors

An ordinary readonly generic class constructor MAY state its exact scalar tuple. Each entry MUST match the independently checked field type at that declared parameter ordinal, without new context or conversion. Explicit and inferred forms MUST use the same qualified ordered instance and budget. Existing checked constructor evaluation order MUST remain unchanged.

#### Scenario: Explicit and inferred share one privately generated instance

- **WHEN** one qualified declaration is constructed with inferred int8 and bool fields and with an explicit matching tuple
- **THEN** both results can occupy the same exact typed local, and the checker and native object use the same concrete instance and getter definitions.

#### Scenario: Field spelling order and type parameter order differ

- **WHEN** a caller spells effectful fields in the opposite order from the declaration
- **THEN** the values are checked by parameter slot but evaluated once in field declaration order.

#### Scenario: A written type is not an implicit conversion

- **WHEN** a default integer literal is used for an explicit narrow slot, a typed field would need widening, or the tuple attempts an unsupported type or annotation
- **THEN** checking refuses, without falling back to an erased product.
