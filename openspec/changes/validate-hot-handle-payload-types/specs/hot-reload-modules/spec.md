## ADDED Requirements

### Requirement: Invariant checked payloads for retained VM reference handles

When an ordinary preservation pass would clone an existing Rc, Arc or Weak handle based on its tag, the VM MUST first require equality of its prior and candidate checked handle types. A mismatch MUST reject the transaction with `E_HOT_SCHEMA_INCOMPATIBLE` before candidate initialization or publication. This check MUST NOT upgrade weak observers or read or retype the old payload.

#### Scenario: Changed payload in a retained slot

- **WHEN** a candidate changes the checked payload of a retained handle in a hot global or an ordinary migrated class field, even between integer widths
- **THEN** the migration MUST report the slot and the conflicting types, leaving the current program, its globals, handles and reload count intact
- **AND** no candidate initializer runs and no candidate body is needed to establish rejection.

#### Scenario: Same checked type during a valid reload

- **WHEN** an otherwise valid candidate keeps the same checked handle types, including equivalent built-in aliases
- **THEN** existing eligible strong and weak handles MUST keep their backing identities, skip replacement initializers, and advance the reload count once.
