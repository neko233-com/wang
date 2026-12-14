## ADDED Requirements

### Requirement: PR5-writer-reader-preflight — Directional declaration compatibility
The Rust record API and additive C entry `wang_embed_record_preflight` MUST compare one explicitly named checked writer declaration to a reader declaration. They MUST preserve the release evolution checks and also require every reader field to be emitted by the writer. Success MUST NOT replace validation of actual save bytes.

#### Scenario: An allowed new field still blocks old saves
- **WHEN** a versioned reader validly adds required IDs 9 and 4, with a hot default on ID 4, to a writer lacking both
- **THEN** release evolution MUST stay valid, while reader preflight MUST report missing ID 4 first without filling any field

#### Scenario: A compatible pair or one engine is examined
- **WHEN** the two pointers denote the same loaded engine, or the reader renames and reorders fields while retiring an old ID with its correct pinned type and higher version
- **THEN** comparison MUST succeed without running code, reloading the program, publishing handles or changing globals
- **AND** normal import MUST still be a separate operation

#### Scenario: The reader cannot accept this writer
- **WHEN** declaration comparison fails because a program or schema is absent, the version goes backwards, a field changes type, a pin is lost, or a required field is missing
- **THEN** the C operation MUST return WANG_ERR_INVALID and report the declaration failure only on the reader, preserving both engines' existing values and result handles

#### Scenario: Live instance and sized name contract
- **WHEN** a required engine pointer is null, or a name with nonzero length has a null pointer
- **THEN** the C operation MUST return WANG_ERR_NULL
- **AND** invalid UTF-8 or a zero-sized schema name MUST NOT be accepted
