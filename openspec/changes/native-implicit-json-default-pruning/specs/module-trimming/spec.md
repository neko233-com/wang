## ADDED Requirements

### Requirement: Implicit native initializer pruning

Ordinary native compilation SHALL reject an explicitly pruned JSON builtin
domain if reachable lowering needs an implicit JSON root for a retained
global or a reflected class field default. It SHALL preserve the ordinary
output eligibility of a declaration that does not emit such a default.
An object built under a policy-only exclusion SHALL NOT satisfy an explicit
request that requires the additional default check.

#### Scenario: Explicit JSON pruning and retained global or reflected initialization

- **WHEN** ordinary native compilation explicitly excludes JSON and would emit a JSON default initializer
- **THEN** it fails with a pruning diagnostic naming the JSON domain and initialization context before publishing a native object or image
- **AND** no interpreter bundle is generated as a fallback

#### Scenario: Unconstructed class mentions JSON

- **WHEN** ordinary native compilation explicitly excludes JSON and a class merely declares a JSON field without a reachable default constructor or other JSON use
- **THEN** this condition alone does not reject the native build
