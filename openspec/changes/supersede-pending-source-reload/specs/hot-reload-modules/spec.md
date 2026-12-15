## ADDED Requirements

### Requirement: Source watch supersedes an unconsumed offer

The source watcher MUST withdraw a pending offer when a tracked input's newly observed bytes differ from the known bytes of that offer.

#### Scenario: A newer source save is rejected before the VM takes the offer

- **WHEN** source watch has queued a checked replacement and later observes different complete bytes for the same tracked input
- **THEN** it withdraws the unconsumed offer under the mailbox lock before checking that observation
- **AND** if the changed bytes are first proven by a failed check's actual source or configuration reads, it withdraws the offer before reporting that rejection
- **AND** neither withdrawal nor rejection changes the installed program or its hot state; a later checked replacement can still install at a VM safe point

#### Scenario: Unavailable inputs and offers already taken

- **WHEN** a poll only says a path is unavailable, missing, unchanged, or lacks known old bytes
- **THEN** that poll alone does not withdraw the offer
- **AND** withdrawal neither augments the watched input graph nor revokes a candidate the VM already took; it does not speak for writes the watcher has not observed
