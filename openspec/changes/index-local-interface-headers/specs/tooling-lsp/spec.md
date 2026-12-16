## ADDED Requirements

### Requirement: Navigate exact local interface header references

Single-buffer editor lookup MUST include unqualified local interfaces in class implements clauses and local type references in ordinary interface method signatures, using original UTF-16 offsets. It MUST NOT link qualified imports to same-named declarations or turn prototype parameter names into rename targets. It MUST NOT load external source.

#### Scenario: Navigate from both declaration headers

- **WHEN** the same buffer contains the declared interface, an unqualified implements clause or a nominal type in an ordinary prototype
- **THEN** lookup returns the declared symbol and includes the exact use positions after BOM, CRLF and supplementary Unicode scalars.

#### Scenario: Do not invent local symbols for imported or prototype names

- **WHEN** a qualified implements or type annotation names an imported member with a same-spelled local declaration, or the query selects a prototype parameter name
- **THEN** the editor leaves the target unresolved without loading other source or returning rename edits.
