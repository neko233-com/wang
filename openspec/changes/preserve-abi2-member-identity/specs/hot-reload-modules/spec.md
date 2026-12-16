## ADDED Requirements

### Requirement: Ordinary ABI2 reopening preserves supplied module identities

An ordinary ABI2 archive reader SHALL use the supplied normalized member for the declared entry, a quoted file import, or an explicitly linked package target. Only a bare package import without an archived link MAY use the embedded package fallback. That fallback SHALL remain distinct from a supplied archive member with the same name and SHALL NOT replace a missing explicit target.

#### Scenario: A local archive member shares an embedded package name
- **WHEN** an archive written from a checked project supplies a quoted file member whose name matches an embedded package
- **AND** the same project also imports the package by its bare name
- **THEN** reopening uses the supplied file and the original archived package target separately
- **AND** if the bare import has no archived link, its embedded fallback remains separate from the quoted member

#### Scenario: A supplied import target is missing
- **WHEN** a quoted file import or explicit package link refers to a missing target member in an otherwise admitted ordinary ABI2 archive
- **THEN** reopening refuses before installing a program with a diagnostic located at the archive source import
- **AND** it does not substitute an embedded package for the missing target

#### Scenario: An alternate source spelling names an explicit link owner
- **WHEN** the sole spelling of a package link owner normalizes to the supplied importing member
- **THEN** reopening uses the explicit target instead of silently falling back
- **AND** distinct spellings of that same owner and package in the link table are refused
- **AND** identical links emitted for repeated imports remain admissible
