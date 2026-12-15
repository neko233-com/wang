## ADDED Requirements

### Requirement: Source-owned global callbacks in cold sequence queries

A reachable checked sequence query MUST include the exact synchronous source target of a proved immutable non-hot function global, or an earlier same-type immutable alias, once that slot is initialized. The checker MUST distinguish a proved invocation, no invocation and an unproven invocation. This step does not forbid unrelated opaque calls or extend native callback support.

#### Scenario: A ready callback reads another global
- **WHEN** cold initialization runs a query with a ready source-owned callback that can read another required global before it is ready
- **THEN** report `E_GLOBAL_INIT_ORDER` at the initiating read or call with the actual reader and declaration notes

#### Scenario: A callback is used as a value or the query will not call it
- **WHEN** a callback is copied, or a query has no callback or an immediately constructed empty receiver
- **THEN** check the operands that execute, including readiness of a callback value read, without invoking its body in the readiness analysis

#### Scenario: No source identity proof
- **WHEN** the callback source is mutable, hot, external, erased or otherwise unproven
- **THEN** this rule adds no inferred target and does not change the acceptance policy for that unproven invocation
