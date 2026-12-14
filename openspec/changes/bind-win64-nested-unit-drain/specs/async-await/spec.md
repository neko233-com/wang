## ADDED Requirements

### Requirement: Commit one nested Unit drain from a checked native Ready callback

The opt-in Win64 backend SHALL transfer a single publication duty to a checked resume parent and SHALL only allow its PC1 Ready invocation to register one nested observer of capture one. It SHALL preserve real terminal state and descendant drain without public ABI changes.

#### Scenario: Nested observer remains dormant

- **WHEN** the outer callback has returned and the nested leaf awaits its external target
- **THEN** the announcement is delivered once after registration, the scope and parent are not terminal, and the dormant leaf owns no worker thread

#### Scenario: Registration or publication fails

- **WHEN** the scope or parent cannot enter its body or returns without a valid announcement
- **THEN** only unpublished registered work is revoked, the certified receiver cannot hang, and the external target is not cancelled

#### Scenario: Admission and delivery are distinct

- **WHEN** the leaf receives a real Failed task on capacity refusal
- **THEN** one announcement is allowed and failure propagates through real descendant completion

#### Scenario: Unauthorized entry

- **WHEN** an unrelated entry, stale callback, wrong capture or duplicate tries to delegate or publish
- **THEN** no additional observer or announcement is accepted and prior single-site and eight-site routes are not confused
