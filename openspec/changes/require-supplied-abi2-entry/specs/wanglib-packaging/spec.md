## ADDED Requirements

### Requirement: Ordinary ABI2 archives supply their selected entry

An ordinary ABI2 archive SHALL contain a source member matching the selected entry under the existing linked-memory name normalization. An embedded package of the same name SHALL NOT satisfy missing entry presence. This SHALL NOT change existing embedded import fallback, explicitly linked dependencies, or precedence for an entry that is actually supplied.

#### Scenario: An embedded name is selected without a transported member

- **WHEN** an otherwise valid archive selects an embedded package name as its entry without supplying that member
- **THEN** the archive SHALL be refused as missing its entry before candidate evaluation or replacement
