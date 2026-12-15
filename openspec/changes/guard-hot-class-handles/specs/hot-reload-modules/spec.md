## ADDED Requirements

### Requirement: Stable physical identity for direct VM class handles

Retaining a direct Rc or Weak class payload MUST require the original runtime key, paired owner and a proven unmodified readonly scalar layout. The VM MUST NOT rekey the object, split its aliases or promote a weak observer.

#### Scenario: Unrelated imports move

- **WHEN** the class keeps its key and paired owner and both declarations are concrete nongeneric classes with the same field names, physical order, checked types and identity field mappings
- **AND** every field is readonly bool, signed or unsigned integer, or string, with matching actual names, tags and integer ranges on the sole inner object
- **THEN** multiple retained clones of the same outer Rc share their original allocation and original object, without applying defaults or rerunning their initializers

#### Scenario: Live and expired observers

- **WHEN** a retained weak observer has the same checked class proof
- **THEN** an expired observer stays expired, and a live observer requires the same control block as a directly retained, type-matched hot Rc global
- **AND** the order of those candidate declarations does not affect the decision

#### Scenario: A class cannot be carried by cloning a handle

- **WHEN** a different module reuses a key, the key moves, the declared or physical layout is unproved, an inner object has another independent strong alias, or a live observer lacks its matching retained root
- **THEN** preserving that handle MUST fail with `E_HOT_SCHEMA_INCOMPATIBLE` before candidate initialization and direct the caller to load cold
- **AND** ordinary bare-object migration, nonclass handle rules and cold loading remain independent
