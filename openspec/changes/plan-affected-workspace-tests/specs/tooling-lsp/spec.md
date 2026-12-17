## ADDED Requirements

### Requirement: Bounded declared-workspace affected test plan

The CLI MUST accept repeatable workspace-relative changed paths via `wang workspace-plan [ROOT] --changed PATH` and emit `wang-workspace-affected/1` only on this opt-in route. It MUST use the bounded explicit local workspace graph and verify each input and its declared owner before reporting a complete plan. It MUST NOT launch Git, hooks, or tests, read source bodies, or write cache or lock files.

#### Scenario: A local source change reaches dependents only

- **WHEN** existing ordinary local `.wang` files are selected by canonical path and exact spelling in a valid workspace
- **THEN** it selects their deepest declared owners and transitive declared dependents in deterministic ready batches, deduplicating changed paths and aliases
- **AND** the output provides test-owner member labels, not executable arguments or a scoped selector; it covers only the declared graph and does not authorize skipping unknown effects.

#### Scenario: A configuration change or uncertainty cannot produce a skinny plan

- **WHEN** an existing workspace declaration or known member config changes, or the workspace has declared lifecycle hooks
- **THEN** a valid plan selects all declared members and reports its fixed full-selection reason
- **AND** unsupported, missing, unowned, redirected, escaping or case-ambiguous paths fail without a partial plan or external paths, including paths in undeclared nested packages or workspaces
- **AND** the no-flag `wang-workspace-plan/1` format and semantics remain unchanged.
