## ADDED Requirements

### Requirement: Shared acyclic scalar execution graph in default Win64 native code

Default self-linked Win64 builds with plugins off SHALL use the VM's verified graph for eligible ordinary synchronous functions with exact bool or integer slots, forward-only edges and no calls. Lowering SHALL preserve checked branch order, local definitions, numeric width and existing failure rules. Other bodies or modes SHALL use existing lowering before emission. The graph SHALL NOT become a public bytecode, archive or ABI format.

#### Scenario: A short-circuit branch reaches an eligible integer operation

- **GIVEN** an eligible checked scalar function with a Boolean guard, typed arithmetic and local assignments
- **WHEN** it is compiled to a fresh default plugin-free Win64 image
- **THEN** the native function uses the verified graph edges, skips the unselected operand and preserves the checked width and selected return.

#### Scenario: A checked graph contains a call or a backedge

- **WHEN** the verified graph contains a call or loop edge, or the function has no admitted scalar proof
- **THEN** the native compiler selects the existing structured path before emitting any graph instructions.
