## ADDED Requirements

### Requirement: Filesystem import I/O location

When the selected filesystem source of an import cannot be opened or read, the loader MUST report the existing I/O error at the selecting import declaration's source path and half-open byte range. Missing project entries without imports remain unlocated. Diagnostics produced by a readable source retain that source's locations.

#### Scenario: A typo in a transitive import after multibyte text

- **WHEN** a loaded source file imports a missing disk module after a comment with multibyte scalars
- **THEN** `wang check --json` reports the loaded importer's exact original byte span and scalar line and columns in the existing diagnostic object, not the root file or a locationless failure.
