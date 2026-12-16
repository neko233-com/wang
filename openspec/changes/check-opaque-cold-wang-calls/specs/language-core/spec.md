## ADDED Requirements

### Requirement: Opaque synchronous Wang calls require cold global readiness

A reachable synchronous Wang operation without a finite target or completed constructive proof SHALL be refused during cold initialization while a required global has not finished. The refusal SHALL identify the initializer call and available provenance, after prioritizing any concrete premature read. This rule SHALL NOT interpret an external body or detached worker as a checked synchronous Wang call.

#### Scenario: The actual interface target is opaque before a required global
- **WHEN** an initializer calls through an opaque interface receiver before a required global is ready
- **THEN** the checker refuses with a located unproven-call diagnostic
- **AND** an actual premature receiver, argument or helper read remains the primary ordering error

#### Scenario: No unready required dependency is possible
- **WHEN** all required globals are initialized, a bounded constructive proof completes, or the operation cannot enter a synchronous Wang body
- **THEN** the opaque-ordering refusal does not apply
- **AND** the existing exact adjacency witness remains restricted to its original root and call site
