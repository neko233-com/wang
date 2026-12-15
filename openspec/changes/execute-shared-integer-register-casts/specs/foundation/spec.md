## ADDED Requirements

### Requirement: Explicit integer casts in a verified scalar graph

A verified forward, call-free scalar graph SHALL execute admitted explicit primitive integer casts in the VM and ordinary Win64 self-linking. The selected edge SHALL convert the initialized operand once at its written target width and signedness. Unsupported operand types or contexts SHALL retain existing lowering before emission; no cast adds a trap or checkpoint.

#### Scenario: Narrowing survives an explicit wider result

- **WHEN** a selected branch narrows a wider integer and then explicitly widens that narrowed value
- **THEN** the result preserves the bits and sign of the first conversion
- **AND** the unselected branch does not perform its conversion.

#### Scenario: A full-width cast changes interpretation, not bits

- **WHEN** an admitted explicit cast switches signedness between two 64-bit integer types
- **THEN** the returned value preserves the bits and has the checked target interpretation.

#### Scenario: The graph cannot preserve the cast contract

- **WHEN** an explicit conversion has no supported operand type or exact written target, or the candidate combines it with an unadmitted control or numeric-failure path
- **THEN** that function retains the previous executor without emitting any scalar graph instructions.
