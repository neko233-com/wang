## ADDED Requirements

### Requirement: Portable checked local package graph

`wang package-graph PATH --portable` SHALL report versioned stable identities for one explicitly selected checked local package tree. It SHALL identify local modules by root-relative package and package-relative file, distinguish embedded sources, sort nodes and checked edges, and report consumed lock hashes. It SHALL return no graph for unsupported inputs and shall not fetch, write, or execute project code. The ordinary graph format remains unchanged.

#### Scenario: Relocate and extend a local graph

- **WHEN** the same checked tree is copied to a different checkout, or an earlier reachable package is added to one copy
- **THEN** relocation preserves the report bytes, and the new package does not change the identities or edges of existing unrelated nodes
- **AND** packages with the same declared name remain distinct, including relative-file and package import edges with the same filename elsewhere

#### Scenario: A checked graph cannot be produced within the selected root

- **WHEN** an actual import would read an outside, redirected, or nonlocal dependency
- **THEN** the command fails without a graph, using the existing local workspace loader guard and sanitized diagnostics
