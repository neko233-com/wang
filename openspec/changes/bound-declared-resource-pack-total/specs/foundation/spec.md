## ADDED Requirements

### Requirement: Explicit producer pack byte limit

The local resource producer MUST accept an optional exact positive decimal u64 aggregate limit (or a typed nonzero u64 in Rust).
After bounded plan admission it MUST compare the authoritative checked sum of declared shard payload lengths, including any reused shard, with the limit before opening any store, writer, retained receipt or source payload.
It MUST leave independent per-shard limits and the no-option path unchanged.

#### Scenario: Exact aggregate budget

- GIVEN two ordered groups of six bytes each
- WHEN the configured per-shard limit is 6 and the aggregate limit is 12
- THEN both limits admit the plan without changing either group

#### Scenario: Aggregate over limit

- GIVEN the same valid plan and an aggregate limit of 11
- WHEN the explicit producer admits the plan
- THEN it rejects with the total of 12 and the limit of 11 before store or payload access

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** The limit MUST NOT imply a disk reservation, scratch limit, or limit on retained historical snapshots.
