## ADDED Requirements

### Requirement: R7-typed-archive-deployment — Shared deployment and consumer admission

The archive writer, CLI, VM, native plugin and Embed MUST share checked deployment roles without treating native compiler triples as archive tags. ABI 2, canonical tags, missing-target server default and existing platform restrictions MUST remain compatible.

#### Scenario: Windows plugin and general Embed have different existing roles
- **WHEN** known archive tags are delivered to the Windows plugin or general Embed entry points
- **THEN** the plugin accepts server, while general Embed accepts the known tags subject to archive program validation
- **AND** a rejected tag does not replace already installed Embed state

#### Scenario: Decode rejects mismatched ABI or role before checking source
- **WHEN** an invalid ABI or a wrong consumer deployment contains invalid Wang source
- **THEN** the corresponding ABI or target error appears before any Wang source diagnostics

#### Scenario: The library command keeps its public deployment names
- **WHEN** the command accepts case-insensitive server/mobile names or encounters the internal app tag or a native triple
- **THEN** successful output keeps its existing canonical target metadata and unsupported inputs do not create an archive
