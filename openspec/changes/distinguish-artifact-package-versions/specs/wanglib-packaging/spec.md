## ADDED Requirements

### Requirement: Separate source release and compiler version

An archive producer MUST preserve the source manifest's version as
package_version without changing the meaning of the existing version field
or its ABI. Readers MUST still load compatible old archives without the new
field. Native and explicit VM package manifests MUST report both declared
package_version and compiler_version independently.

#### Scenario: Source and compiler versions differ
- **GIVEN** a package declaring release 7.2.3 and a Wang compiler of a different release
- **WHEN** it is archived or built as a binary
- **THEN** each artifact records both versions without conflating them
