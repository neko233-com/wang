## ADDED Requirements

### Requirement: Native package cache inspection

The Windows native backend SHALL implement Fs.Exists for files and directories and dispatch supported Sys.Exec without silently substituting the interpreter.

#### Scenario: Inspect a local package cache

- **WHEN** a local tool creates a directory and queries it before and after removal
- **THEN** native presence agrees with the interpreter and process results preserve the exit code and output

#### Scenario: Following an ancestor loop

- **WHEN** a sandbox path links back to a strict ancestor directory, including an in-root parent
- **THEN** the interpreter MUST report SandboxViolation on follow and still allow lstat on the link
