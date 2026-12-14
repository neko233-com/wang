## ADDED Requirements

### Requirement: Opt-in checked native object reuse
The Windows x64 MSVC native self-link build SHALL accept an explicit
`--incremental` with `--no-plugins`. Reuse SHALL follow current import,
policy and semantic checks. An object hit SHALL skip native emission and
preserve the exact object and reflection evidence, while linking a new executable.
Other build paths SHALL NOT accept project-controlled or shared cache objects.

#### Scenario: Exact warmed checked input
- **WHEN** the checked source and package graph, selected policy and options, exact compiler image and ISA all match a valid OS-user-authenticated receipt
- **THEN** the build skips Cranelift code generation, writes the validated object and links the executable again

#### Scenario: Body, interface or policy changes
- **WHEN** a source byte, resolved dependency, lock receipt, checked interface, module policy, pruning choice or compiler input changes
- **THEN** the frontend checks the current program and the previous entry cannot authorize the build or substitute its old object

#### Scenario: Invalid or inaccessible receipt
- **WHEN** a record is missing, too large, corrupted, incomplete, from another user, or not a relocatable x64 COFF object
- **THEN** the compiler treats it as a miss and uses the ordinary native pipeline
