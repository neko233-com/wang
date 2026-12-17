## ADDED Requirements

### Requirement: Explicit finite protected C consumer

The opt-in Win64/MSVC C session SHALL use caller-provisioned App trust and
an independent sole-owner provider. It SHALL expose only the finite checked
entry, idle authenticated offers, and session end. It SHALL bound incoming
and installed wire reads before parsing, keep the driver outside short
provider transactions and reject same-thread reentry. It SHALL not extend
the ordinary ABI, CLI, or native activation paths.

#### Scenario: Derive only the exact nonsecret provisioning binding

- **WHEN** the caller supplies exact V1 sizing, valid public App configuration, and a 32-byte output buffer
- **THEN** return exactly the binding the matching session passes to provider acquire
- **AND** do not accept a secret or archive, call a provider, or create or authorize an activation slot

#### Scenario: Refuse invalid provisioning inputs

- **WHEN** the ABI sizing, fixed output length, or public App configuration is invalid
- **THEN** refuse without modifying the caller's output buffer

#### Scenario: Start and hot-replace an App

- **WHEN** the provider explicitly supplies Fresh and the exact authorized bootstrap is present
- **THEN** only the authenticated committed image may run its checked finite entry
- **AND** the newer compatible image uses the retained hot slot

#### Scenario: Reopen without rollback

- **WHEN** the provider supplies Enrolled without a new bootstrap
- **THEN** reread and authenticate only the exact installed wire before cold execution
- **AND** do not fall back to Fresh or treat prior process state as restored

#### Scenario: Refuse untrusted updates

- **WHEN** a candidate is old, unauthenticated, or incompatible with the finite checked entry
- **THEN** do not activate the candidate
- **AND** an unresolved provider or commit observation stops the session without fallback
