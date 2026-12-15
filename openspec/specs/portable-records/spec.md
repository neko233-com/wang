# 可移植宿主记录

## Purpose

Versioned Wang data records for embedding consumers, separate from hot reload, package archives and native object layouts.

## Requirements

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

### Requirement: PR2-canonical-record-bytes — Bounded portable V1 bytes

A writer MUST encode all current active fields in ascending numeric ID order, with explicit ID, schema version, type tag and byte count. V1 uses fixed little-endian integers, finite IEEE floats and UTF-8 with no native padding. The format MUST bound each whole record to 1 MiB and 1024 fields, independent of the archive or host ABI version.

#### Scenario: Independent processes agree on canonical bytes
- **WHEN** a standalone host writes a record and exits before a fresh host loads it
- **THEN** the record bytes match a published golden image independently of host handles and class field spelling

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

### Requirement: PR4-explicit-host-record-abi — Caller-owned exported bytes and detached handle

`wang-embed` MUST expose separate additive record export/import operations. Export reads an initialized checked global; import selects the explicitly expected schema and only registers a new detached instance after all checks. No other global or alias is automatically updated. The current ABI layouts and existing symbols MUST remain compatible.

#### Scenario: An application opts into applying a valid record
- **WHEN** a C process writes bytes which a later process reads
- **THEN** the reader can explicitly pass its fresh returned handle to a Wang restoration function, without automatically overwriting its existing state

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

### Requirement: PR6-explicit-record-chain — One bounded, caller-selected WNGR1 route

The Rust record API MUST support a route of 1 through 32 explicitly supplied adjacent increasing releases for one schema ID. It MUST preserve retained values by numeric ID and validate all fields, including retired and unused values. This does not change ordinary import, release preflight, the adjacent fill API or the C ABI.

#### Scenario: Each transition requires its own explicit mode
- **WHEN** the Rust record API processes a route
- **THEN** it MUST require exact writer bytes, validate each release pair and accept a re-encode step only when no required ID is added, or a fill step only with newly required IDs and a complete exact destination seed.

#### Scenario: A rename can precede a fill without applying a live record
- **WHEN** a checked release renames or retires fields, and a later release adds required fields
- **THEN** the caller can request each transition in order and receive only the final canonical WNGR1 bytes
- **AND** fields retained across steps keep their prior values even when a later seed supplies other values or field names are reassigned

#### Scenario: A delayed wire pin requires evidence
- **WHEN** a previously active ID becomes an untyped tombstone and a later release adds a wire pin
- **THEN** the route MUST compare the pin to the last active wire type in the supplied history, even across compatible steps
- **AND** a new pin without a corresponding active declaration in the supplied history MUST be refused; existing pinned tombstones in the starting declaration remain binding

#### Scenario: No intermediate publication
- **WHEN** any transition skips, repeats, downgrades or exceeds the version range, has the wrong mode, loses or reuses a tombstone, changes a retained type, or consumes invalid, unknown, incomplete or wrongly versioned data
- **THEN** the whole call MUST fail without returning intermediate bytes, executing code, registering a handle or mutating live state
- **AND** the existing 1 MiB and 1024 active field limits MUST hold for every input, seed and intermediate result, even if a later step would reduce the record
