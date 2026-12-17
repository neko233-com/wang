## ADDED Requirements

### Requirement: Find checked uses before a CLI rename plan

Wang MUST let an agent query the exact local declaration and complete set
of compiler-proved direct call tokens for a symbol in the existing
CLI rename scope without supplying a replacement name. The query MUST
return stable package-relative UTF-8 byte ranges and the same snapshot
identity used by rename. It MUST NOT generate replacement edits or
modify inputs, build artifacts, locks or caches.

#### Scenario: Querying a function by declaration or use

- **WHEN** a function has a checked local call and an aliased file-import call
- **THEN** both cursors return the same declaration and stably ordered uses
- **AND** the same spelling in another module, literal or comment does not count

#### Scenario: The use report cannot be certified

- **WHEN** the snapshot pin is stale or a possible use lacks compiler binding evidence
- **THEN** the query refuses with no partial report
