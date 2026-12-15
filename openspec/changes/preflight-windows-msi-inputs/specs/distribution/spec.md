## ADDED Requirements

### Requirement: Local Windows MSI payload preflight

The local Windows MSI builder MUST verify the requested architecture and image role of both required payloads before starting WiX.

#### Scenario: Reject wrong local build inputs

- **WHEN** the local Windows MSI builder selects `wang.exe` and `wang_host.dll` for x64 or ARM64
- **THEN** both PE32+ machine values match the selected target, with executable and DLL roles respectively
- **AND** a missing, truncated or mismatched input stops before creating installer output or starting WiX
- **AND** the default ARM64 source directory is the ARM64 target's release directory, not the default x64 directory

#### Scenario: Check candidate inputs without building

- **WHEN** `-PreflightOnly` receives an explicit local source directory and version
- **THEN** the shared gate returns one `wang-msi-inputs/1` receipt with file names, roles, target and SHA-256 calculated from the same open streams that supplied the PE headers
- **AND** it omits absolute paths and starts neither Cargo, WiX nor a payload
- **AND** the receipt does not attest a built MSI, runnable image, signature, installed state, or same-source build
