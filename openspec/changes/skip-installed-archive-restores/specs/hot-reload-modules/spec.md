## ADDED Requirements

### Requirement: Retain an already installed watched archive

The CLI archive watcher MUST preserve a running generation when the next consumed offer has exactly its installed archive bytes.

#### Scenario: Restore the live image after rejecting a replacement

- **WHEN** a different archive is refused and the CLI later observes the exact previously installed bytes
- **THEN** the VM consumes the offer at its normal safe point without reevaluating globals, restarting the entry, incrementing its reload count, or emitting an installation notice
- **AND** a distinct compatible archive can still install later

#### Scenario: Same live image supersedes queued work

- **WHEN** an observation of the live bytes replaces a pending unconsumed candidate
- **THEN** the slot honors that latest offer, and the VM checks it against the image actually installed at consumption
- **AND** if a different image was already committed, the old bytes follow normal replacement checks instead of a no-op

The installed digest is separate from the observer baseline. Initial
load or replacement records it only on successful installation; a
successful non-observed installation clears it. This is not authenticity,
ABI or native plugin unloading metadata.
