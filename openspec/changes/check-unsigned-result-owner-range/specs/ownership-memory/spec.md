## ADDED Requirements

### Requirement: Local strong Result proof admits one certified unsigned range

Default Win64 self-linking without plugins SHALL apply the single-site local strong Result proof to a top-level exclusive uint32 or uint64 range only with paired immutable same-width formal bounds and one checked cursor/formal Bool Eq/Ne operand of the original private leaf. The existing unsigned comparison, body-entry poll, Result carrier, and live-owner cleanup SHALL remain unchanged. Other unsigned reads, shadowed roles and unsupported scopes SHALL NOT gain eligibility.

#### Scenario: Unsigned cursor and copied comparison use the original edge

- **WHEN** a proved uint32 or uint64 range evaluates the one checked Result site after replacing its local strong owner
- **THEN** unsigned comparison and the body-entry poll lead to the unchanged Result call, Err releases current departing owners and returns without the latch, and Ok releases the iteration owner before advancing
- **AND** an empty range does not evaluate the Result operand

#### Scenario: An unsigned value lacks this exact proof

- **WHEN** bounds are not direct immutable matching formals, a protected role is shadowed or reassigned, an unsigned formal/read is not accounted for, or the Bool edge is not the certified comparison of that cursor and formal
- **THEN** this rule grants no native owner replacement and does not change ordinary Result propagation
