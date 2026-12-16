## ADDED Requirements

### Requirement: Explicit Rust native archive watchers retire superseded pending offers

When the explicit Rust native archive watcher refuses a changed image whose complete envelope was established, it SHALL remove a different digest-bearing offer still in its single-producer mailbox before reporting the refusal. It SHALL NOT change the already installed generation or revoke an offer the VM already took.

#### Scenario: A complete changed image fails native owner admission

- **WHEN** a newer complete archive is refused by the Rust owner's native archive admission
- **THEN** a different unconsumed queued archive SHALL be retired, and a later compatible archive SHALL still be able to commit against the retained live state

#### Scenario: A poll cannot establish a complete newer rejection

- **WHEN** a poll sees an unavailable or incomplete archive, or is stopped before publication
- **THEN** it SHALL NOT withdraw the pending offer
