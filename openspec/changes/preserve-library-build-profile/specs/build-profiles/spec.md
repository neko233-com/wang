## ADDED Requirements

### Requirement: Library builds preserve the selected module profile

`wang build --mode lib --profile NAME` MUST check the project with the selected profile and publish only its effective policy in the archive. It MUST NOT compile under the default policy after validating a profile name. Without a selected profile, ordinary library builds and `wang build-lib` retain the default policy.

#### Scenario: Selected profile denies a reference allowed by default
- **WHEN** the selected profile denies a module used in the entry and the default policy allows the reference
- **THEN** both checking and library packaging reject the reference with E_MODULE_DENIED
- **AND** neither a new archive nor its pack manifest is published

#### Scenario: Selected profile grants a reference denied by default
- **WHEN** the selected profile grants a referenced module omitted from the default allow list
- **THEN** library packaging succeeds and the archive retains only the effective profile permissions, including base and selected denials

#### Scenario: Unknown profile or no profile
- **WHEN** an unknown profile is requested
- **THEN** library packaging fails without publishing either output
- **AND** omitting the profile still selects the same default permissions as the dedicated library command
