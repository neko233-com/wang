## ADDED Requirements

### Requirement: Local workspace build plan

The CLI MUST offer an explicit local-only workspace build plan using production workspace output routing and the checked frontend. A success MUST report relative member/output paths, effective module policy and configured hook phases, without running hooks, Git, application code, codegen or writing output, lock or cache files. Failure MUST NOT return a partial plan.

#### Scenario: Same-name packages use distinct routes

- **WHEN** a caller in a trusted workspace root selects its root, at least two discovered members, a single ordinary relative output leaf, the native target, and a valid shared profile if specified
- **THEN** the compact `wang-build-plan/1` report gives stable member order and actual routed output directories without merging members by name
- **AND** it distinguishes unrestricted module policy from an empty allow set and reports requested plugin host configuration separately from module authority
- **AND** it reports configured before, after and on-fail phases without reading their source as hooks, running them or promising that a later build will succeed

#### Scenario: Routing or checked local inputs cannot be planned

- **WHEN** the invocation is unsupported, routing fails, a selected profile is unavailable, or source cannot be checked in local-only mode
- **THEN** the plan exits unsuccessfully with no partial result, no absolute source paths or raw diagnostic text, and no fallback to a build
