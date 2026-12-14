## ADDED Requirements

### Requirement: Validate the Windows x64 runtime pair for the hex decoder
The Windows x64 AOT build MUST check the FS and types entries actually selected for embedding, using the linker's first-prefix rule on the canonical-first, deterministic manifest. A selected FS object MUST own the external `wang_hex_encode` function and not `wang_hex_decode`; types MUST own `wang_hex_decode` and not `wang_hex_encode`. A reference is not a definition.

#### Scenario: A tracked object and a generated object straddle the symbol move
- **WHEN** the selected objects have the old ownership, a missing definition, a duplicate owner, or are not AMD64 COFF relocatables
- **THEN** the build MUST reject them before emitting the object table with a diagnostic naming the object and the runtime regeneration script
- **AND** it MUST NOT silently substitute a backup or execute a native image

#### Scenario: Only the tracked object is present
- **WHEN** a checkout has a valid new FS and no types companion
- **THEN** a partial build MAY proceed with the explicit missing-object warning, without claiming a complete native toolchain or falling back to a VM
