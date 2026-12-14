## ADDED Requirements

### Requirement: Retain packed Windows runtime unwind records by live edges

For an unassociated multi-record runtime `.pdata` contribution the Windows x64 self-linker MUST distinguish a function's reverse unwind edge from a direct address of the table. An external definition or relocation in discarded input MUST NOT root that table or otherwise unreachable code, data, imports or unwind metadata. Generated user sections and associative groups retain their existing ownership rules.

#### Scenario: Unused networking code has a table reference
- **WHEN** a live entry and unused network function share an unwind table and only the unused network feature addresses that table, or the table has only an unused global name
- **THEN** the entry retains its own complete runtime-function record with original addends and matching unwind data
- **AND** the network function, private data, unwind record and Winsock import are omitted

#### Scenario: Live table reference or second owner
- **WHEN** a retained relocation addresses the packed table, including via an external provider
- **THEN** its original contiguous contribution and its entire transitive closure survive even if a single owner was reached first
- **AND** when multiple owners are independently live their records are retained once each and sorted by their final code addresses
