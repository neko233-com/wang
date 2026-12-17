## ADDED Requirements

### Requirement: Publish a fresh Win64 native generation

An explicitly requested new local Win64 native server or App generation SHALL check source and validate its native image, object and pack report in an owned sibling before publishing the directory with one no-replace rename. It SHALL refuse an occupied output or unsupported route without writing to prior generations. It SHALL neither activate a product nor change ordinary or session build behavior.

#### Scenario: Publish two successive native generations

- **WHEN** the caller builds two revisions into different unoccupied generation names
- **THEN** each successful name contains exactly its own native image, object and pack report
- **AND** the first generation remains unchanged when the second is created

#### Scenario: Refuse to replace an occupied generation

- **WHEN** the requested name already exists or becomes occupied before final publication
- **THEN** the attempt fails without replacing the existing files
- **AND** cleanup is restricted to checked paths in its own stage

#### Scenario: Publish and manually reselect a previous native App generation

- **WHEN** a caller explicitly requests two Win64 native App generations from an admitted local package directory
- **THEN** the publisher SHALL verify each staged image is an AMD64 PE32+ GUI executable before the no-replace rename and report App/bin-aot mode and target
- **AND** the caller can launch either exact generation, including the unchanged prior one, without the publisher selecting or moving it
- **AND** passing a direct source file for App publication SHALL refuse before creating a generation
