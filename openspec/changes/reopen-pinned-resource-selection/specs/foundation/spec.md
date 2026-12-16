## ADDED Requirements

### Requirement: Caller-pinned resource selection receipt
The opt-in local resource selection SHALL export a bounded canonical receipt for
its exact held top index, namespace and process-local generation. Reopening
SHALL first verify the independently supplied receipt digest, version, exact
framing and expected namespace; then verify the exact installed top index
under fresh store custody. It SHALL NOT open a writer, child or payload, search
or fall back, write a file, or promise load order or downgrade protection.

#### Scenario: Restore an explicitly retained selection
- **WHEN** the caller provides exact receipt bytes, an independently retained
  digest, the expected namespace and the installed pinned top index
- **THEN** the reopened reader selects that index at the persisted local
  generation and subsequent reads still require separate payload checks

#### Scenario: Refuse unauthenticated or missing state
- **WHEN** receipt bytes, version, expected namespace, pin or the installed top
  index do not match
- **THEN** no selection is returned and no alternate index is tried
