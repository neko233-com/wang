## ADDED Requirements

### Requirement: Opt-in tracked read-only place writes

The ownership check MUST report E_BORROW_WRITE for a checked field or
index write, or a vetted builtin mutator, on a tracked read-only borrowed
parameter or alias within the reachable user package. The normal check
MUST preserve its existing behavior. A freshly owned storage location MUST
remain writable.

#### Scenario: Branch-local rebind restores ownership
- **GIVEN** a local initially refers to a borrowed class handle
- **WHEN** every incoming edge assigns a new independent class before a write
- **THEN** the new write is allowed

#### Scenario: Indexed and field writes through aliases
- **GIVEN** a default borrowed parameter or a known direct projection of it
- **WHEN** a reachable operation writes through the borrowed storage
- **THEN** opt-in checking reports E_BORROW_WRITE while normal compilation is unchanged

#### Scenario: Imported implementations are not attributed to the client
- **GIVEN** a project imports a dependency with mutable methods
- **WHEN** checking ownership for the client
- **THEN** the new write check does not report the dependency implementation as client code
