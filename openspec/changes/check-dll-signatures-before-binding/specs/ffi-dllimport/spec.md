## ADDED Requirements

### Requirement: Checked library declarations before any lookup

For a library-bound declaration the checker SHALL admit only concrete signed
or unsigned integer, floating-point and ptr parameters, the same result
types or void, at most fourteen parameters and at most eight floating-point
parameters. The interpreter and native adapter MUST recheck this contract
before binding. A by-value buffer is not a pointer declaration.

#### Scenario: Unused import outside the signature contract

- **WHEN** an otherwise valid library block contains a declaration with an unsupported slot or excess parameters
- **THEN** checking MUST fail without resolving any symbol, even if no function calls it
- **AND** absent a more specific existing diagnostic, E_FFI_SIGNATURE identifies the unsupported or first excess type

#### Scenario: An import declares type variables

- **WHEN** a library declaration is generic even though it has only scalar slots
- **THEN** checking MUST reject the declaration rather than assuming one erased calling convention

#### Scenario: A supported buffer argument

- **WHEN** a Wang buffer or view binds to a declared ptr parameter
- **THEN** the declaration remains eligible; this does not admit returning a buffer by value or transfer its ownership
