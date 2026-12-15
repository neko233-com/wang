## ADDED Requirements

### Requirement: Enforce the checked embedder's embedded package ceiling

An opted-in checked C engine MUST enforce its own embedded package ceiling before any candidate initialization or migration.

#### Scenario: Source and cold or hot archive agree on actual package authority

- **WHEN** a checked engine supplies a nonempty list of registered embedded package names
- **THEN** source and ABI2 archive admission MUST check each named edge and its transitive edges, including calls through aliases
- **AND** a linked package's selected source must equal the engine's own embedded bytes for that package, not merely share a name, path or archive label
- **AND** the host MUST independently recheck the checked graph before adopting it; ordinary archive target, ABI and baked policy checks still apply

#### Scenario: Unproven input does not change live state

- **WHEN** a candidate selects an ungranted package or an unproven owner, a fallback file or an ambiguous edge
- **THEN** the checked embedder MUST report a compile refusal without starting its globals or callbacks, rewriting the result slot, or replacing the previous live generation

Legacy initialization and checked zero-count initialization retain their previous behavior. This first role does not authenticate arbitrary external packages or control builtin namespaces, host callback registration, raw DLL imports, or filesystem access.
