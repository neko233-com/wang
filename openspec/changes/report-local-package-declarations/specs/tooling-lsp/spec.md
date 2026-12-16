## ADDED Requirements

### Requirement: Opt-in local package declaration projection

The local graph query with --declarations MUST report a separately versioned document with sorted declarations per checked package. A declaration MUST be selected only for a checked import from that package to a local target. The mode MUST NOT resolve unused inputs or disclose their coordinates. Default output MUST stay unchanged, and combining this mode with --portable MUST be refused.

#### Scenario: Unselected declaration without an accessible provider

- **GIVEN** a checked local app with a missing unused directory, an unused Git declaration, and a selected local alias
- **WHEN** an agent asks for declarations
- **THEN** only the selected local alias is marked selected, with no added dependency reads or coordinates disclosed

#### Scenario: An embedded name is not a selected declaration

- **WHEN** the loader selects an embedded name also listed in the manifest
- **THEN** that manifest declaration remains not selected
