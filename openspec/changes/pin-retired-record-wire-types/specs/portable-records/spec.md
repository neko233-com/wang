## MODIFIED Requirements

### Requirement: PR1-record-schema — Explicit shallow record schema

Checking MUST validate `@WangRecord(id,version)` independently of the hot schema. Records MUST use nongeneric classes, explicit numeric field IDs and reserved IDs, and support only bool, sized integers, finite scalar floats and UTF-8 string. Both schemas can share numeric field annotations, but their identities, versions and compatibility checks remain separate.

#### Scenario: Pinned retired scalar type is separate from hot state
- **WHEN** a portable record declares a tombstone `@WangReservedField(id = ..., wire = "bool")`
- **THEN** checking MUST recognize only the canonical WNGR1 scalar names for `wire`, and the wire pin MUST affect only the portable record contract even on a dual-marked class
- **AND** old untyped tombstones MUST remain valid

#### Scenario: Existing hot declarations are unaffected
- **WHEN** an ordinary check sees hot-only bytes or JSON fields and a separate scalar record
- **THEN** the legacy hot declaration remains valid; an independently marked record cannot declare those unsupported fields

#### Scenario: Release validation compares old and new declarations
- **WHEN** a new release tries to reuse or omit a tombstone, change a retained field type, downgrade the schema, omit a tombstone for a retired ID, or change the wire shape without increasing its version
- **THEN** comparison with the prior declaration MUST reject it
- **AND** a newly retired typed pin MUST match the formerly active type, previously pinned types MUST be retained exactly, and pinning a previously untyped tombstone MUST increase the record version

### Requirement: PR3-strict-record-reading — Compatibility and detached publication

A reader MUST check the entire record and require every current field. Only known retired IDs from strictly older writers can be discarded. Future writers, same-version tombstones, unknown IDs/types, malformed bytes and missing fields MUST be rejected. No hot default or initializer may run during import.

#### Scenario: Old and new version matrix
- **WHEN** a current host reads older data with every required ID still present and no type changes
- **THEN** it reads the old value by ID, including rename/reorder and a retired ID recorded by that older writer
- **AND** a lower-version reader rejects data from a newer writer instead of silently downgrading it

#### Scenario: Same-size retired payload cannot substitute another scalar type
- **WHEN** older bytes include a pinned retired ID with a known but different type tag, even where the byte length is valid for both types
- **THEN** the reader MUST reject the record before publishing any value

#### Scenario: Fail without observable partial mutation
- **WHEN** the record is rejected or the export destination is too short
- **THEN** import MUST leave caller handle and engine state intact, and export MUST NOT write any partial payload
