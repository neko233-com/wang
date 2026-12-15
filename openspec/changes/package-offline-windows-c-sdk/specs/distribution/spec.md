## ADDED Requirements

### Requirement: Offline Windows x64 C SDK package

The offline SDK packager SHALL create a non-replacing, reproducible Windows x64 C SDK ZIP from independently approved source-bound inputs.

#### Scenario: Approved embedding SDK

- **WHEN** the caller supplies the approved source, version, ABI and file digests
- **AND** its isolated input directory contains exactly the AMD64 Wang embed DLL, its MSVC `.dll.lib`, the checked v1 C header and the repository MIT license
- **THEN** the offline packager verifies the approved input digests and fixed roles before publishing
- **AND** it writes those exact payload bytes and a path-free, versioned manifest in a fixed entry order with fixed timestamps
- **AND** the same approved bytes produce the same ZIP bytes in the same Windows packaging environment

#### Scenario: Inputs or output not admissible

- **WHEN** the approval digest does not match, a payload is stale or absent, an extra sibling is present, the import archive is static or has a different provider, or the destination exists
- **THEN** packaging refuses without publishing a partial package or replacing a previous output
- **AND** it performs no compiler execution, DLL loading, installer activity or network acquisition

The caller is responsible for authenticating its external approval record. This
requirement does not certify binary signatures, dependency licensing, release
publication, install behavior, or other platforms.
