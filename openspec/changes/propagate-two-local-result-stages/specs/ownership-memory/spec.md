## ADDED Requirements

### Requirement: Two checked Result stages clean their live local owners
Default self-linked Windows x64 without plugins MUST admit two immutable Result.Try binds on one reachable straight-line lexical chain with proved local Rc<int64>/Arc<int64> replacement. Both sites MUST satisfy the existing copied-operand and Result layout checks. The first Err MUST skip the second stage. Each Err MUST retain its exact error and release its current departing owners once in reverse order. Ok MUST keep live owners until their lexical exit.

#### Scenario: The first recoverable stage fails
- **WHEN** preparation returns Err before an owner is replaced and an inner owner is acquired
- **THEN** the application stage is not called, the initial owner is released once, and the preparation error is returned

#### Scenario: The second stage exits after replacement
- **WHEN** preparation succeeds, the local owner is replaced, and application returns Err or Ok with a live inner owner
- **THEN** the former owner is already released, and exit releases the inner owner before the replacement and preserves the correct scalar Result

#### Scenario: Another site has no straight-line proof
- **WHEN** a frame needs a third site, or two sites cross branches, loops, sibling scopes, or an unreachable suffix
- **THEN** that frame does not receive the two-site local ownership plan
