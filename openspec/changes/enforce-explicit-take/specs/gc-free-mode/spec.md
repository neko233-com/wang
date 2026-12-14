## ADDED Requirements

### Requirement: Checked direct transfer of a shallow class handle

A contextual take modifier MUST require ordinary build/run/check to prove
a fresh, unexposed shallow class handle. A direct take call MUST invalidate
the local at its operand's evaluation turn in both backends. Reading a moved
binding MUST report E_MOVE_USE; an unproved owner MUST report E_TAKE_OWNER.

#### Scenario: Import and forward an owned handle
- **GIVEN** a fresh local passed to a known taking function in another module
- **WHEN** its formal is passed to a second checked taking function
- **THEN** the value reaches the callee and the caller bindings cannot be read again

#### Scenario: A later call operand reads the moved local
- **GIVEN** the first operand consumes an owned local
- **WHEN** evaluating an ordered later argument would read that local
- **THEN** normal checking reports E_MOVE_USE before execution

#### Scenario: Existing use of the modifier spelling as an identifier
- **GIVEN** a declaration with a parameter named take followed immediately by a colon
- **WHEN** it is parsed
- **THEN** that parameter keeps its previous borrowed semantics

### Requirement: Take signatures do not expose unchecked invocation

Functions with take parameters MUST use direct named checked calls only.
Unsupported declarations or invocation routes MUST fail explicitly. Take
functions MUST NOT be exported as native linker entry points.

#### Scenario: A host attempts to bypass the transfer proof
- **GIVEN** a function has an explicit take parameter
- **WHEN** a host or indirect caller tries to invoke it without a checked direct call
- **THEN** the function does not run
