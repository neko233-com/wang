## ADDED Requirements

### Requirement: Native exclusion by a checked direct package
An explicit native `--prune=pkg:KEY` MUST select the exact checked direct package owner without changing authorization.

#### Scenario: Equal display names and overlapping declarations
- **WHEN** two external packages share a display name, version and file names, and several application dependency keys resolve to one of them
- **THEN** the selector uses the case-sensitive declared key in the application's checked package imports, not a local alias, stem, display name or load order
- **AND** all loaded source modules of that owner are excluded together across aliases; another owner and shared transitive or embedded packages remain unless separately excluded

#### Scenario: The request has no proven owner
- **WHEN** a selector resolves only in a dependency, only as an alias, to a virtual library, to a mixed file/package boundary or to no unique external source entry
- **THEN** native planning refuses before cache lookup or object emission rather than guessing or producing a VM bundle

#### Scenario: Authorization and retained references still win
- **WHEN** a selected package imports a denied dependency or a remaining initializer or reachable call uses an excluded declaration
- **THEN** checking still rejects denied imports and native compilation still rejects retained references; neither case publishes a new native product

#### Scenario: Legacy selectors and cache are separate
- **WHEN** a bare module selector, manifest deny or another exact package request is used on the same graph
- **THEN** existing bare stem and builtin matching stays ASCII case-insensitive, manifest policy is not reinterpreted, and the native cache binds the exact package key set in a separate domain
- **AND** successful native retention rows expose a deterministic exclusion reason or null; actual initialized behavior and product bytes remain separate evidence
