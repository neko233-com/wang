## ADDED Requirements

### Requirement: Private finite protected App entry

The opt-in Windows x64 MSVC publisher archive implementation SHALL keep this finite entry private to the exclusive protected App owner. It SHALL authenticate and commit the exact eligible App before invoking its checked Wang `main`.

The entry admits only one zero-argument Int32 main over one hot Int32
slot. Its executable frame adds a small positive literal and returns the
slot. No transaction lease is held through execution. The current-record
observation is not check-and-dispatch atomicity or a durable execution
counter across owners. An unresolved frame quarantines the existing owner.
The experiment does not authorize enrolled restart execution, rollback,
external effects, or any public or native entry.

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
