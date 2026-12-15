## ADDED Requirements

### Requirement: Shared acyclic scalar execution graph in default Win64 native code

For default self-linked Win64 builds with plugins off, eligible ordinary synchronous scalar functions SHALL compile from the same verified internal register graph available to the VM. Eligibility SHALL require exact bool or integer slots, forward control flow and no calls inside the graph. Native lowering SHALL preserve the checked branch order, local value definitions, numeric width and existing failure conventions. Unsupported bodies or modes SHALL select the existing lowering before emission. The graph SHALL NOT be a public bytecode, archive or ABI format.

#### Scenario: A short-circuit branch reaches an eligible integer operation

- **GIVEN** an eligible checked scalar function with a Boolean guard, typed arithmetic and local assignments
- **WHEN** it is compiled to a fresh default plugin-free Win64 image
- **THEN** the native function uses the verified graph edges, skips the unselected operand and preserves the checked width and selected return.

#### Scenario: A checked graph contains a call or a backedge

- **WHEN** the verified graph contains a call or loop edge, or the function has no admitted scalar proof
- **THEN** the native compiler selects the existing structured path before emitting any graph instructions.
