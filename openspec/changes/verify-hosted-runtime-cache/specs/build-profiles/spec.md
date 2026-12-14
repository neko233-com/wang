## ADDED Requirements

### Requirement: Verify hosted runtime cache entries before linking

Hosted and cross-runtime C object cache hits MUST match their recorded content
digest. Missing or mismatched receipts MUST trigger reconstruction. A compiler
failure MUST NOT overwrite a prior artifact. Default in-tree self-linking
MUST NOT invoke a C compiler to perform this verification.

#### Scenario: An incomplete object appears in the cache
- **GIVEN** a correctly linked program and a subsequent invalid cached runtime object
- **WHEN** the same source is built in the hosted route again
- **THEN** the object is regenerated and executable behavior is unchanged
