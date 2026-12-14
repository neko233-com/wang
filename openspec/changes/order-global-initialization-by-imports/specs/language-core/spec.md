## ADDED Requirements

### Requirement: Shared dependency-first global initialization
Checking, VM initialization and native code generation MUST consume the same global order. A module MUST initialize after its imported dependencies outside its mutual-import component. Resolve imports and visit them from the entry in source declaration order, independent of local aliases or module IDs. Globals initialize in source order with legal defaults available before explicit initializers. Native pruning filters the plan.

#### Scenario: Shared dependency in an import diamond
- **WHEN** two imported modules import the same dependency and one initializer reads a dependency global
- **THEN** both entry import declaration orders evaluate that read after the dependency initializes, including after source archive roundtrip and in native binaries.

#### Scenario: Independent imports and import aliases
- **WHEN** no remaining dependency constrains the next component
- **THEN** the ready component containing the latest first-visited module goes first, and merely renaming an import alias does not alter order.

#### Scenario: Mutual imports and defaults
- **WHEN** modules in a cyclic group read an earlier slot or a valid scalar default
- **THEN** modules in the group run in reverse first-visit order in source, archive and native; a direct or transitively checked read before a required initializer still fails with E_GLOBAL_INIT_ORDER.

#### Scenario: Native pruning
- **WHEN** an unrelated module is pruned
- **THEN** retained initializers preserve their order, removed initializers do not run, and a retained operation cannot reference a pruned global.
