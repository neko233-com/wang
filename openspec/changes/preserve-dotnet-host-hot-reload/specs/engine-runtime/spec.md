## ADDED Requirements

### Requirement: ER-dotnet-hot-reload — C# host hot and cold loads are distinct

The C# host wrapper MUST route `HotReload` to `wang_embed_hot_reload` and `LoadBytecode` to the cold `wang_embed_load_bytecode` entry point.

#### Scenario: A .NET host loads three runtime versions in one engine
- **WHEN** it hot-loads compatible code followed by an incompatible archive
- **THEN** compatible hot state is retained and the incompatible archive leaves the last compatible state serving
- **AND** an explicit subsequent cold load initializes the newly loaded globals from scratch
