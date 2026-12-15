## ADDED Requirements

### Requirement: Publish a fresh Win64 native generation

An explicitly requested new local Win64 server generation SHALL check source and validate its native image, object and pack report in an owned sibling before publishing the directory with one no-replace rename. It SHALL refuse an occupied output or unsupported route without writing to prior generations. It SHALL neither activate a product nor change ordinary or session build behavior.

#### Scenario: Publish two successive native generations

- **WHEN** the caller builds two revisions into different unoccupied generation names
- **THEN** each successful name contains exactly its own native image, object and pack report
- **AND** the first generation remains unchanged when the second is created

#### Scenario: Refuse to replace an occupied generation

- **WHEN** the requested name already exists or becomes occupied before final publication
- **THEN** the attempt fails without replacing the existing files
- **AND** cleanup is restricted to checked paths in its own stage
