## ADDED Requirements

### Requirement: Checked local package graph query

`wang package-graph [PATH] [--profile NAME] [--json]` MUST report one versioned `wang-package-graph/1` JSON document from the existing checked local-source loader. It MUST NOT fetch or start Git, execute project code, or write project files, locks or package caches. Only declared local path and embedded dependencies participate.

#### Scenario: Distinct same-name packages and consumed lock identity

- **WHEN** a local application checks with two different parents selecting distinct transitive packages with the same name
- **THEN** the graph MUST keep distinct ordered query-local package and module IDs, checked direct edges, and a SHA-256 of each consumed lock or null if absent
- **AND** the lock digest MUST come from the same byte sample used for that load, without a second read or any claim about Git contents

#### Scenario: Safe failure without a partial graph

- **WHEN** local discovery, profile, loading or checked analysis fails
- **THEN** the query MUST exit 1 and return diagnostics with no graph; directory/file labels and locations MUST be relative where representable and otherwise null
- **AND** output MUST NOT include absolute filesystem paths, raw lock text, remote coordinates or unfiltered diagnostic prose
