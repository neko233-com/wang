## ADDED Requirements

### Requirement: Bounded incremental syntax reuse during source watch

Source watch MUST reuse successfully parsed syntax only with the same module
identity and exact bytes. The cache MUST bound module count and source bytes
and MUST NOT retain syntax errors, authorization, or type checking.

#### Scenario: One changed dependency in a warm project
- **GIVEN** a program and its dependency have been parsed already
- **WHEN** the dependency changes while the importer remains identical
- **THEN** only the dependency is reparsed and its new interface is checked

#### Scenario: A new profile denies a previously warm import
- **GIVEN** a package import is present in cached syntax
- **WHEN** the active profile denies that package
- **THEN** the syntax hit does not bypass the denial
