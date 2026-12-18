## MODIFIED Requirements

### Requirement: Contextual match expressions
Wang MUST recognize `match (subject) { pattern [if (guard)] => expression, ... }` as a value expression without reserving the identifier `match`. VM, archives and Cranelift SHALL preserve a single subject evaluation, ordered pattern/guard tests, and evaluation of only the winning expression. All arms participate in type checking and retention analysis.

#### Scenario: Exhaustiveness and reachability
- **WHEN** matching a boolean or nominal enum without a wildcard
- **THEN** every value must have an unguarded arm; missing names are reported by E_MATCH_MISSING and a previously covered pattern by E_MATCH_UNREACHABLE

#### Scenario: Open domains and structural patterns
- **WHEN** matching integers, strings, arrays, lists or read-only lists
- **THEN** check constants against the subject type, require a catch-all for open domains, compare list lengths before indexing and match a single optional `..` against zero or more items without allocating a slice; `_` ignores one value

#### Scenario: Condition, fallback and result
- **WHEN** a matched pattern has a false boolean guard
- **THEN** continue with the next arm; guard-only coverage is insufficient, guard and branch effects cannot be speculated, and all results must fit one non-void type

#### Scenario: Infer an empty scalar Option from checked sibling arms
- **WHEN** a valid match has no expected type and all result arms other than direct builtin None independently agree on one exact scalar Option type
- **THEN** direct checked builtin zero-argument None arms adopt that type regardless of source order, with no change to the original runtime evaluation order
- **AND** a match consisting only of bare None keeps the bool default; conflicting concrete payloads, overridden calls, malformed calls, and invalid guards retain their ordinary checks

#### Scenario: Compatibility and tooling
- **WHEN** using a function named `match` without a following arm block
- **THEN** retain ordinary call semantics, and index references inside subject, variant patterns, guards and arm results as normal source references

#### Scenario: Exact Boolean sequence heads
- **WHEN** the subject is an array, list, or read-only list with the exact Boolean element type
- **THEN** unguarded `[]`, `[true, ..]`, and `[false, ..]` SHALL cover the whole subject without a catch-all. The empty arm covers length zero and the complementary heads cover all nonempty lengths.
- A guarded arm SHALL NOT contribute to this coverage. This rule SHALL NOT infer coverage for nested patterns, suffix patterns, or other positions.

