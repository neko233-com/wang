## ADDED Requirements

### Requirement: Bounded declared-workspace affected test plan

The CLI MUST accept repeatable explicit changed paths through `wang workspace-plan [ROOT] --changed PATH`. Only this opt-in route emits `wang-workspace-affected/1`. It MUST reuse the bounded explicit local workspace declaration and dependency graph, validate each changed path as an ordinary current file with exact canonical relative spelling, and identify the deepest declared owner without absorbing an undeclared nested package or workspace. It MUST emit only plans, no Git, test or hook processes, source-body reads, or cache/lock writes.

#### Scenario: A local source change reaches dependents only

- **WHEN** one or more existing local `.wang` files in a valid declared workspace are selected by exact paths
- **THEN** the plan shows those owners and their transitive declared dependents in deterministic ready batches, deduplicating changed paths and paths reached through identical dependency edges
- **AND** structured test arguments remain relative to the workspace and never include a shell command, and the report describes declared graph coverage without granting permission to skip unknown effects.

#### Scenario: A configuration change or uncertainty cannot produce a skinny plan

- **WHEN** an existing workspace declaration or known member config changes, or the workspace has declared lifecycle hooks
- **THEN** a valid plan selects all declared members and reports its fixed full-selection reason
- **AND** unsupported, missing, unowned, case-ambiguous, escaping or redirected input otherwise fails without a partial plan and without exposing out-of-scope paths
- **AND** the no-flag `wang-workspace-plan/1` format and semantics remain unchanged.
