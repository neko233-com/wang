## ADDED Requirements

### Requirement: Bind selected Windows x64 types to its local sources

When a Windows x64 types asset is selected, the build MUST require exactly one matching external function definition for its input marker. The ordered manifest covers the freestanding types C file and its checked-in Windows includes. The marker MUST NOT be a public runtime operation, a PE export or a new runtime dependency.

#### Scenario: An input changed without changing the exported runtime functions

- **WHEN** the selected types object has no marker, has a stale or duplicate marker, or merely refers to the expected name
- **THEN** the build MUST refuse to embed it and point to the types-only refresh command
- **AND** it MUST NOT reinterpret a missing types companion as a validated native toolchain

#### Scenario: A developer refreshes only the types lane

- **WHEN** `scripts/build-aot-runtime.ps1 -TypesOnly` is used on a Windows x64 development checkout
- **THEN** the script MUST compile only that lane, preserve FS, sync and log, and publish to the canonical types path only after a successful compile and equal pre/post input fingerprints
- **AND** a failed compile or occupied staging slot MUST NOT replace the existing object

#### Scenario: Source-identical checkouts

- **WHEN** relative input names, ordering and file bytes are identical in different directories
- **THEN** their input markers MUST agree irrespective of absolute paths or timestamps
