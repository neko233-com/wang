## ADDED Requirements

### Requirement: Windows companion file reservation
For a plain local lock file in a stable sandbox, Windows `FsLockExclusive` SHALL require the existing write grant and acquire an OS share reservation without waiting or changing existing bytes. It SHALL return `AlreadyExists` for an incompatible open, preserve the input path, and publish a token only for a checked held file. Only closing that lock token releases this acquisition; unlock SHALL NOT delete the file.

#### Scenario: Existing file is held by a second process
- **WHEN** another process holds a write reservation on a private marker
- **THEN** an equivalent normalized lock request returns `AlreadyExists` without truncating that file
- **AND** after the other handle closes the next acquire and unlock preserve the same file bytes

#### Scenario: Write authority is absent
- **WHEN** a caller without the write grant tries to acquire a lock on a new marker
- **THEN** acquisition fails without creating it.
