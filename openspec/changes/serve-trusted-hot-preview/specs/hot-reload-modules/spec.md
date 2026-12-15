## ADDED Requirements

### Requirement: Owner-trusted scalar preview worker

The opt-in Wang stdio worker MUST exchange versioned bounded frames and publish only a compatible generation from its own checked pending proposal.

#### Scenario: A local owner opens a preview

- **WHEN** a local owner starts a plain Wang executable with hot-session --trusted-stdio and supplies one bounded frame containing the manifest and virtual source files
- **THEN** the worker checks exactly those bytes with no package acquisition, external binding, or capability
- **AND** it admits only checked bool/int64 scalar declarations and simple operations, ordinary exact direct calls, and void results; all callable bodies, including uncalled functions and untaken branches, must pass
- **AND** the worker does not expose ambient host input, output, arguments or environment to the program

#### Scenario: Prepare leaves the active worker untouched

- **WHEN** the owner prepares a compatible replacement and performs another call before commit
- **THEN** the worker reports only one local proposal ticket and the call still uses the installed generation
- **AND** a matching commit consumes that proposal and reports the new generation and stable service IDs only after successful installation
- **AND** a rejected or discarded proposal does not change the installed code or state, and a consumed or wrong ticket does not authorize publication

#### Scenario: Protocol input is exact and bounded

- **WHEN** a request has a wrong version, excess records, an incomplete or oversized frame, or an invalid JSON shape
- **THEN** the worker emits one machine-readable refusal and exits without dispatching that frame or a following one
- **AND** a correctly framed operation with a wrong scalar channel or incompatible candidate stays recoverable and cannot report a previous value as success
- **AND** quit or clean EOF drops the worker and any pending proposal without background processes