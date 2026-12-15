## ADDED Requirements

### Requirement: Supersede an obsolete queued archive offer

After refusing a complete changed archive, the CLI watcher MUST remove any different unconsumed archive offer before reporting the refusal.

#### Scenario: A newer complete archive is refused

- **WHEN** the watcher's normal read produces different bytes, the supported archive envelope parses in full, and its existing ABI, deployment, link, source or capability validation refuses it
- **THEN** a different archive offer still in the mailbox is removed before the refusal diagnostic
- **AND** the active generation and its hot values remain installed, a VM-owned offer is not revoked, and a later compatible archive can still commit

#### Scenario: Missing or incomplete evidence

- **WHEN** the archive is unavailable, the read fails, the bytes are unchanged, or the existing envelope parser cannot establish a complete supported image
- **THEN** the observation cannot withdraw the pending archive offer
- **AND** existing diagnostics and duplicate suppression are unchanged

This rule applies to the CLI interpreter's archive watcher. It does not change source watchers, native-plugin adapters, archive admission, the wire format or installed-image identity.
