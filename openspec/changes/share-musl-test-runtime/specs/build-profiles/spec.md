## ADDED Requirements

### Requirement: Process-local hosted runtime sharing in native tests
An x64 musl native test invocation MAY reuse validated hosted runtime
objects from its own process-owned temporary scope for the same runtime
source, host target and compiler invocation. Reuse SHALL NOT substitute
an executable, remove per-file linking, or consume prior process or
repository-owned objects.

#### Scenario: Eligible parallel musl files
- **WHEN** native tests in one command have identical runtime inputs and no generated C thunks
- **THEN** their separate static ELFs use the same verified runtime objects, preserving link trimming and behavior

#### Scenario: Ineligible or unavailable sharing
- **WHEN** the compiler, flags or target cannot be verified, shared preparation fails, or generated C thunks are required
- **THEN** the build uses the ordinary per-file native path without reusing a mismatched or unverified object
