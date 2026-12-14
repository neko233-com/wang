## ADDED Requirements

### Requirement: Directly known local arena lifetime

Ordinary checking MUST refuse a Get on a directly bound arena slot or an Alloc through a directly bound arena owner when the checked lexical flow establishes that the origin frame may already have ended. Provenance MUST distinguish independent frames. Existing runtime guards MUST continue to handle untracked lifetimes.

#### Scenario: Explicit End precedes a tracked use
- **WHEN** a checked path runs End on a locally initialized frame and may subsequently read its directly allocated slot or allocate another slot
- **THEN** the compiler reports `E_ARENA_ENDED` at the offending use without requiring an ownership flag.

#### Scenario: No ended predecessor reaches the use
- **WHEN** a slot belongs to a separate live frame or the path that ended its frame returns before that use
- **THEN** the original live-frame behavior is preserved.
