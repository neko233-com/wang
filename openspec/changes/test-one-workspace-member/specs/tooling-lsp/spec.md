## ADDED Requirements

### Requirement: Explicit declared-workspace member test selection

The CLI MUST accept one exact declared owner via `wang test ROOT --workspace-member ID`, with bounded local discovery. JSON listing and local VM execution MUST use the same prechecked entry-file cases, excluding imported annotations. It MUST reject ambiguous ownership and MUST NOT run lifecycle hooks, Git or native builds, or write cache or locks itself. Other test routes MUST retain their existing semantics.

#### Scenario: Listing and execution agree on one exact member

- **WHEN** a trusted explicit local workspace elects one canonical member path
- **THEN** listing reports only the checked cases from selected test file entries owned by that member and execution schedules those same cases
- **AND** declared nested roots and imported annotations do not enroll additional tests; permitted imports and initializers are not sandboxed.

#### Scenario: An uncertain owner or unsupported route cannot execute tests

- **WHEN** the requested owner is unknown, an undeclared nested marker is found, workspace hooks are declared, or the bounded admission fails
- **THEN** no partial case list is returned and no test is executed
- **AND** this selector does not automatically run an affected plan or change legacy directory, native or all-member discovery.
