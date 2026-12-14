## ADDED Requirements

### Requirement: Explicit default for a newly migrated ordinary enum field
VM preservation of an unmarked class instance MUST permit an added ordinary enum field to select one explicit `@default(member = "Name")` from its checked candidate declaration. It MUST NOT evaluate an initializer, choose by raw integer, use implicit zero or change the compatibility rules for fields that already exist.

#### Scenario: New nested state under a retained alias
- **WHEN** a candidate adds a class whose enum field names an existing member in its single default annotation
- **THEN** migration MUST initialize that field using the member's exact checked code, preserving aliases and independence of distinct instances
- **AND** a later valid reload MUST retain the live member rather than applying the annotation again

#### Scenario: Missing or invalid member
- **WHEN** an added field lacks a valid single explicit member, names a variant absent from the exact enum, or applies the member clause to a non-enum field
- **THEN** VM migration MUST reject the candidate with E_HOT_SCHEMA_INCOMPATIBLE and the field path before publication, keeping the previous generation usable for retry

#### Scenario: A retained member is no longer compatible
- **WHEN** a previously installed value loses its enum owner, member name or encoding
- **THEN** migration MUST reject the candidate even if a valid default is present, and MUST NOT replace the live value
