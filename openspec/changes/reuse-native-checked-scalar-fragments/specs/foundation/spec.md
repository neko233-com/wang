## ADDED Requirements

### Requirement: Bounded native scalar reuse after a checked root miss

The opt-in Win64 MSVC self-linker MUST freshly load, authorize and check
the current build. On a whole-object miss it MAY reuse only a matching,
bounded authenticated fixed-frame Int64 fragment. Otherwise it MUST use
normal emission. Object construction, linking and unwind emission MUST
be preserved.

#### Scenario: An independent scalar leaf survives a dependency body edit

- **GIVEN** one ordinary checked native graph with two reachable eligible Int64 leaves in separate modules under the existing cache opt-in
- **WHEN** one leaf body changes and the complete object misses
- **THEN** the changed leaf MUST take normal backend emission
- **AND** the unaffected leaf MAY reuse authenticated code only when the compiler, root scope, effective policy and configuration, target ABI, exact checked module and verified current lowered function match
- **AND** the final object and linked PE MUST match the corresponding same-input uncached build, including existing PE exception data

#### Scenario: Invalid current inputs and damaged fragments are not stale hits

- **WHEN** the current check rejects the edited dependency interface
- **THEN** the build MUST fail before using any cached code or replacing the existing artifacts
- **AND** an otherwise valid input with a damaged, ineligible or mismatched fragment MUST use normal backend emission instead

#### Scenario: Keep other execution and publication lanes unchanged

- **WHEN** a target, profile or function fails the ordinary self-link and exact fixed-RBP fragment admission
- **THEN** no fragment may contribute code
- **AND** this optimization MUST NOT grant new source capabilities, select a different linker or add OS unwind records
