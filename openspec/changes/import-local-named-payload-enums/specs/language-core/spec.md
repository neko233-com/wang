## ADDED Requirements

### Requirement: Direct source-file imports of named payload enums

A source-visible named unit/int32 payload enum SHALL be usable through a checked relative source-file import in the project. Qualified type names, case constructors and case patterns SHALL identify the loaded declaration, not the alias or declaration shape. The VM and native backend SHALL consume the same checked case. Payload-bearing function signatures SHALL remain private and called only within that function's module; no host or native export ABI is introduced.

#### Scenario: State shared by independent source modules

- **WHEN** gameplay modules import the same source enum under distinct aliases and construct or match its cases locally
- **THEN** the aliases have one declaration identity, selected payloads bind after the tag check, and source, rechecked archive and default Windows PE agree on output and guard order.

#### Scenario: Provenance and privacy remain closed

- **WHEN** a named case is requested through a private declaration, a package or otherwise unproven edge, an ambiguous archive import graph, or a different declaration with the same cases
- **THEN** no named case may be checked by that use. Ordinary integral enum semantics and unrelated legacy archive alias resolution remain unchanged.

#### Scenario: Native product exclusions

- **WHEN** a retained constructor or payload pattern belongs to a source module excluded from the native product
- **THEN** lowering reports the excluded owner instead of embedding the case descriptor; merely referencing the imported type does not itself retain unrelated functions.
