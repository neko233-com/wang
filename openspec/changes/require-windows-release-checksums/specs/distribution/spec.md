## ADDED Requirements

### Requirement: Windows installer release checksum gate

Release-driven Windows installation and activation MUST require a readable SHA256SUMS with an unambiguous valid digest for the selected asset.

#### Scenario: Unavailable or invalid checksum information

- **WHEN** the selected release has no SHA256SUMS, the table cannot be downloaded or read, or the selected entry is missing, malformed or conflicting
- **THEN** the PowerShell installer stops before it extracts a package or changes the active version or PATH, even if the selected version already exists locally

#### Scenario: Verified new package or explicit local selection

- **WHEN** installing from the selected release requires downloading a package
- **THEN** the installer compares the downloaded bytes against that release's selected digest before extraction
- **AND** a mismatch leaves the active version unchanged
- **AND** an explicit local `-Use` of a previously installed version still follows the local path without fetching a release

The table checks artifact integrity relative to the chosen release; it
does not add an independent signature or revalidate cached executables.
