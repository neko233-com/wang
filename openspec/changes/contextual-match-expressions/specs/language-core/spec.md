## ADDED Requirements

### Requirement: Contextual match expressions
Wang MUST recognize `match (subject) { pattern [if (guard)] => expression, ... }` as a value expression without reserving the identifier `match`. Source interpreted by the VM, source archives consumed by a compatible VM, and Cranelift native code SHALL preserve a single subject evaluation, ordered pattern/guard tests, and evaluation of only the winning expression. All arms participate in type checking and retention analysis.

#### Scenario: Exhaustiveness and reachability
- **WHEN** matching a boolean or nominal enum without a wildcard
- **THEN** every value must have an unguarded arm; missing names are reported by E_MATCH_MISSING and a previously covered pattern by E_MATCH_UNREACHABLE

#### Scenario: Open domains and structural patterns
- **WHEN** matching integers, strings, arrays, lists or read-only lists
- **THEN** check constants against the subject type, require a catch-all for open domains, compare list lengths before indexing and match a single optional `..` against zero or more items without allocating a slice; `_` ignores one value

#### Scenario: Condition, fallback and result
- **WHEN** a matched pattern has a false boolean guard
- **THEN** continue with the next arm; guard-only coverage is insufficient, guard and branch effects cannot be speculated, and all results must fit one non-void type

#### Scenario: Compatibility and tooling
- **WHEN** using a function named `match` without a following arm block
- **THEN** retain ordinary call semantics, and index references inside subject, variant patterns, guards and arm results as normal source references
