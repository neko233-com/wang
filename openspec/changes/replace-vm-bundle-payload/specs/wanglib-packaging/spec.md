## ADDED Requirements

### Requirement: Reusing a VM bundle replaces all prior terminal payloads

A VM bundle writer MUST copy the nonempty plain runtime prefix exactly once, then write only the newly supplied nonempty payload and its unchanged WANGBIN trailer. It MUST locate prior layers using the reader's structural magic and length rules without searching arbitrary runtime bytes.

#### Scenario: Previously bundled runtime

- **WHEN** an explicit VM runtime ends with one or more contiguous valid payload/trailer pairs
- **THEN** packaging the same new payload produces exactly the bytes of a direct build from its plain runtime and leaves the supplied runtime unchanged.

#### Scenario: Ordinary runtime bytes

- **WHEN** the end of the remaining runtime does not match a full WANGBIN trailer
- **THEN** the writer preserves the entire remaining prefix, even if it contains an internal marker.

#### Scenario: Invalid framing

- **WHEN** a recognized layer has a zero or out-of-range length, the remaining prefix is empty, or the new payload is empty
- **THEN** the writer rejects the request before staging and does not replace the prior destination.
