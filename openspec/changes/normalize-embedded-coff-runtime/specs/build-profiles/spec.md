## ADDED Requirements

### Requirement: Path-independent embedded freestanding COFF

The Windows x64 freestanding runtime embedded in the Wang toolchain MUST exclude checkout-path-dependent CodeView and MSVC checksum data. With the same source and MSVC toolchain, two checkout paths MUST produce the same tracked embedded runtime object. The runtime code, linker-visible section numbering and non-metadata relocations MUST be preserved.

#### Scenario: Build the same runtime in two locations
- **GIVEN** equal freestanding sources compiled by the same toolchain at two absolute paths
- **WHEN** the runtime merger embeds chkstk
- **THEN** both normalized objects are byte-identical and can link and run the Windows native player
