## ADDED Requirements

### Requirement: Private finite protected App entry

The opt-in Win64/MSVC publisher archive SHALL authenticate and commit the exact eligible App before executing its checked Wang `main`. Entry stays private to the exclusive owner and admits only a zero-argument Int32 frame that increments its sole hot Int32 slot by a small literal and returns it. Release the short transaction lease before dispatch. Unresolved execution quarantines the owner. Record observation is not atomic with dispatch or a durable execution counter.

#### Scenario: Execute the first package and hot replacement

- **WHEN** the owner explicitly starts Fresh with an independently pinned eligible archive and commits an eligible newer archive for the same hot slot
- **THEN** the entry uses only the exact checked installed project and observes the already-authenticated active record under the same fence before dispatch
- **AND** the newer entry uses the retained hot state, not its own cold initializer

#### Scenario: Refuse unproved entry

- **WHEN** the release is old, tampered, requires capabilities, or cannot prove the same sole hot Int32 slot and bounded executable frame
- **THEN** it cannot authorize a new entry or replace the previous record
- **AND** unavailable or inconsistent observed owner state denies dispatch without fallback

#### Scenario: Reissue the same image

- **WHEN** a higher authenticated sequence commits the exact same image
- **THEN** the owner keeps the original installed checked project and grants at most one dispatch for the new sequence in the same in-memory owner
