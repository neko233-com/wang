## ADDED Requirements

### Requirement: PR5-explicit-adjacent-fill — Caller-supplied values for newly required IDs

An explicit WNGR1 migration MUST compare installed writer and reader declarations for one schema ID. It MUST require an adjacent increasing version, valid release evolution and at least one newly required field. Each input MUST be a complete record for its exact declaration. This operation MUST NOT relax ordinary preflight or import.

#### Scenario: Retain values across a rename and add required fields
- **WHEN** the caller supplies an exact old record and an exact new seed with different values for retained fields
- **THEN** every retained numeric ID MUST use the old value, regardless of field spelling or order
- **AND** only new IDs MUST use the seed, only properly retired IDs may disappear and output MUST be canonical bounded WNGR1 bytes

#### Scenario: Only one intentional upgrade
- **WHEN** a version is skipped or downgraded, the versions coincide, a record has the wrong version, history is incompatible or no field needs a supplied value
- **THEN** the operation MUST reject the request without writing a record or registering an instance
- **AND** an ordinary compatible rename or retirement MUST remain directly readable by the existing import path

#### Scenario: Publish only complete bytes
- **WHEN** a host requests the required size, supplies a short destination or would exceed the merged record limit
- **THEN** a valid query or short destination MUST report the complete size without writing a partial payload
- **AND** an invalid migration including an oversized merge MUST leave both output and size untouched
- **AND** the operation MUST NOT run a Wang initializer, apply live state, register handles or write files
