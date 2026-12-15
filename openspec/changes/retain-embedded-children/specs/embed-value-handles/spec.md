## ADDED Requirements

### Requirement: EH5 explicitly retaining an embedded child

The C host MUST be able to retain a sequence element, map value or class field that is itself an array, list, map, set, queue or class instance. Each success MUST issue an independent, engine-local token for the same backing cell. An ordinary read or iteration MUST NOT implicitly acquire a token. Retaining a child MUST NOT change the last call result token.

#### Scenario: Ownership follows a selected value, not a slot

- **WHEN** a host retains the same child twice and mutates it through one token
- **THEN** another holder sees the mutation, including Wang when passed a live token
- **AND** replacing the slot or releasing the parent or one token does not invalidate a different retained token

#### Scenario: A retain cannot publish a child

- **WHEN** a host selects a scalar or JSON child, a missing entry, or a released or foreign parent
- **THEN** the operation reports unsupported value, invalid selection or stale handle respectively, without publishing a token or writing the output
- **AND** the existing entries can still be read and released independently

#### Scenario: Choosing a string key

- **WHEN** the key length is positive
- **THEN** the host supplies exactly that many UTF-8 bytes, including any embedded zero
- **AND** with zero length, a non-null pointer denotes a NUL-terminated key and a null pointer denotes the empty key
