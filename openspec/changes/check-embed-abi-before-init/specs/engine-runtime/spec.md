## ADDED Requirements

### Requirement: C host admission before config access

The embedding DLL SHALL offer a checked entry independent of package and record versions. The caller supplies its embedding ABI version and the byte sizes of WangConfig, WangValue and WangError. Existing v1 symbols and values 0 through 9 MUST retain their meanings.

#### Scenario: A native host requests a different ABI or size

- **WHEN** the version or any of the three sizes differs
- **THEN** the library MUST return WANG_ERR_ABI_MISMATCH (10) before reading configuration, constructing an engine or consulting a callback
- **AND** neither the caller's output slot nor an existing live engine changes

#### Scenario: Matching contract with a valid config

- **WHEN** all four scalar inputs agree and the host supplies an initialized config and a separate writable engine slot
- **THEN** success MUST transfer one independently owned instance, released by the existing shutdown call
- **AND** returned strings remain sized borrowed UTF-8; only retained references or separately acquired result tokens incur a value release, and private object representations are not passed to the host

#### Scenario: Existing container and data boundaries

- **WHEN** a C program examines a top-level JSON result
- **THEN** the current implementation SHALL classify it as OBJ with an opaque result token and no private layout
- **AND** that classification alone MUST NOT permit retaining a nested JSON value or make JSON into a class

#### Scenario: Required storage is absent

- **WHEN** the version and sizes match but the config or output slot is null
- **THEN** the result MUST be WANG_ERR_NULL and no engine is created or published
