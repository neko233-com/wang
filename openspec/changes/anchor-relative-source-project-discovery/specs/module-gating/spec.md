## ADDED Requirements

### Requirement: Direct file discovery is independent of relative entry spelling

A direct source-file invocation MUST search from the file's containing directory up through all of its ancestors, not stop at the caller's working directory. For a single checkout, equivalent absolute, bare and nested relative names MUST resolve to the same package root, dependency base, module policy and checked native source fingerprint. A discovered root MUST NOT be an empty path. The explicitly selected file remains the entry. Directory invocations keep their existing package-root rules.

#### Scenario: Invoke the same file from a package root and from a nested directory
- **WHEN** a source file uses a local dependency declared in an ancestor manifest whose default entry is another file
- **THEN** absolute, package-relative and bare file paths select that source, use the ancestor's dependency and produce equal checked native source fingerprints

#### Scenario: Parent module policy and lock apply to a bare filename
- **WHEN** a source file below a package is invoked from its containing directory
- **THEN** a disallowed reference or invalid package lock produces the same rejection as an absolute invocation instead of using synthetic open-package defaults

#### Scenario: A nearer manifest is damaged
- **WHEN** a child manifest between the source folder and a valid package root cannot be parsed
- **THEN** direct source discovery reports that nearer manifest without falling back to the outer package
- **AND** a relative path to a manifest below the working directory keeps a relative diagnostic location
