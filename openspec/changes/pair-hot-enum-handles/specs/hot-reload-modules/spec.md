## ADDED Requirements

### Requirement: Direct ordinary enum payloads of retained VM handles

The VM MUST compare direct ordinary enum handle payloads by paired module, enum name and complete member-to-code mapping, not graph-local key equality. It MUST preserve the handle kind and never promote weak observers for this check.

#### Scenario: One checked owner receives a different module number

- **WHEN** an otherwise compatible hot reload retains an Rc, Arc or Weak directly carrying an ordinary enum and the old and new declarations have the same paired owner, name and complete codebook
- **THEN** module numbering and declaration order alone do not prevent reuse of the same backing allocation or observer, including an expired weak observer
- **AND** the retained initializer remains skipped

#### Scenario: Equal graph-local keys do not establish identity

- **WHEN** the paired owner or enum name differs, a member is added, removed or renamed, or any code changes, even for an unobserved member
- **THEN** the checked handle comparison fails, preserving the existing E_HOT_SCHEMA_INCOMPATIBLE path before candidate initialization
- **AND** neither the old value nor the liveness of an observer can override the mismatch

This rule does not remap classes, payload-bearing enums or nominal arguments nested inside another payload.
