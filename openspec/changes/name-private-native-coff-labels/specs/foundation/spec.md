## ADDED Requirements

### Requirement: Standalone native private labels are explicit and preserve ABI

The optional ordinary Win64 COFF policy SHALL rename only eligible
non-public functions already declared Local. It SHALL use deterministic
reserved names, reject conflicts, and verify the emitted private definitions
before writing output. Existing APIs SHALL preserve names. The policy SHALL
preserve import, export, entry, linkage and stable language identities and
SHALL NOT emit a source map or change cache or hosted routes.

#### Scenario: The same program is compiled under both policies

- **WHEN** a standalone program calls a private Local function, a public
  Local function, and ordinary Export functions
- **THEN** only the private Local name changes, and the real instruction
  sections and relocation identities otherwise agree

#### Scenario: An extern claims the reserved namespace

- **WHEN** an opted-in source contains an extern using the reserved prefix
- **THEN** the build refuses rather than reclassifying a definition or import
