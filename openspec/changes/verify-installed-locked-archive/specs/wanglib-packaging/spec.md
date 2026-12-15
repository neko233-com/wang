## ADDED Requirements

### Requirement: Explicit installed-lock comparison of ordinary archives

When explicitly enabled, comparison SHALL check only already-installed clean Git packages at the declaring lock pins and honor application constraints. It SHALL check actual manifest, optional lock and Wang source bytes against regular entries in the pinned commit before following imports. The candidate SHALL remain opaque. Neither mode SHALL fetch, repair packages, run lifecycle hooks or execute the candidate.

#### Scenario: Compare a complete installed dependency graph

- **WHEN** the user selects this mode and a trusted reference with a complete installed locked dependency graph
- **THEN** the ordinary encoder produces the reference bytes for comparison without modifying the inputs or candidate
- **AND** equality or difference retains its existing result code

#### Scenario: Report unverifiable installed inputs

- **WHEN** a required installed dependency cannot be verified against the declaring lock and actual consumed bytes
- **THEN** the command reports unverified with status 2 rather than changing the cache or comparing unverifiable reference bytes

#### Scenario: Leave default comparison unchanged

- **WHEN** a trusted reference imports a Git package but installed-lock comparison was not selected
- **THEN** the existing local-only comparison declines the reference even if its package is installed
