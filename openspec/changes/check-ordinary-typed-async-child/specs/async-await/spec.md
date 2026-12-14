## ADDED Requirements

### Requirement: Checked single-child ordinary async integration

The isolated typed compiler SHALL bind named ordinary async starts by qualified declaration, preserve argument order and declare whether each start produces unit or int32. A nonescaping child SHALL be awaited only once at its checked site. Unproved starts or awaits MUST NOT receive synchronous evaluation, a blocking join, or a second public launcher.

#### Scenario: Two checked direct calls and one terminal match

- **WHEN** ordinary main binds a private unit consumer and the consumer binds a private one-input int32 worker followed by an immediate child await
- **THEN** the two start sites SHALL retain distinct typed descriptors, the consumer SHALL have one initial start followed by PC 1 and Stop, and the await SHALL produce only the nominal Ready(int32), Cancelled() or Failed() shape

#### Scenario: Incorrect ownership or nominal identity

- **WHEN** the program aliases or re-awaits the child, awaits a Join status, uses a lookalike enum or omits a terminal arm
- **THEN** checking SHALL reject it before any launch, without reinterpreting it as the previous synchronous dialect

#### Scenario: Unit fixture compatibility and mode isolation

- **WHEN** an already-proved unit fixture is checked without an ordinary typed start
- **THEN** its existing explicit continuation path SHALL keep its original PC, targets and result contract
- **AND** the default compiler SHALL NOT accept the typed child example as an alternate start mode
