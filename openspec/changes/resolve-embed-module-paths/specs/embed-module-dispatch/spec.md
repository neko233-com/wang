## ADDED Requirements

### Requirement: Deterministic embedded Wang module dispatch

A host call MUST interpret an empty module selector as the entry module. Otherwise, an exact checked archive-relative path MUST take precedence over any basename; `/` and `\` separators and an optional leading `./` and `.wang` suffix MUST be supported for qualified lookup. A basename without an exact match MUST resolve only if it identifies exactly one module.

#### Scenario: Exact path is independent of the source import order
- **WHEN** a checked archive has a root `logic.wang` alongside nested modules with the same name
- **THEN** `logic.wang` and `logic` MUST call the root module
- **AND** a qualified selector MUST call its exact module

#### Scenario: Ambiguous and missing selectors do not run Wang code
- **WHEN** the host supplies a basename matching two nested modules without an exact path match
- **THEN** the call MUST report `WANG_ERR_NO_FUNCTION` with possible paths in deterministic order and MUST leave Wang state and the caller's output unchanged
- **AND** a missing qualified selector MUST NOT fall back to another path
