## ADDED Requirements

### Requirement: PR6-explicit-record-chain — One bounded, caller-selected WNGR1 route

The Rust record API MUST support a route of 1 through 32 explicitly supplied adjacent increasing releases for one schema ID. It MUST preserve retained values by numeric ID and validate all fields, including retired and unused values. This does not change ordinary import, release preflight, the adjacent fill API or the C ABI.

#### Scenario: Each transition requires its own explicit mode
- **WHEN** the Rust record API processes a route
- **THEN** it MUST require exact writer bytes, validate each release pair and accept a re-encode step only when no required ID is added, or a fill step only with newly required IDs and a complete exact destination seed.

#### Scenario: A rename can precede a fill without applying a live record
- **WHEN** a checked release renames or retires fields, and a later release adds required fields
- **THEN** the caller can request each transition in order and receive only the final canonical WNGR1 bytes
- **AND** fields retained across steps keep their prior values even when a later seed supplies other values or field names are reassigned

#### Scenario: A delayed wire pin requires evidence
- **WHEN** a previously active ID becomes an untyped tombstone and a later release adds a wire pin
- **THEN** the route MUST compare the pin to the last active wire type in the supplied history, even across compatible steps
- **AND** a new pin without a corresponding active declaration in the supplied history MUST be refused; existing pinned tombstones in the starting declaration remain binding

#### Scenario: No intermediate publication
- **WHEN** any transition skips, repeats, downgrades or exceeds the version range, has the wrong mode, loses or reuses a tombstone, changes a retained type, or consumes invalid, unknown, incomplete or wrongly versioned data
- **THEN** the whole call MUST fail without returning intermediate bytes, executing code, registering a handle or mutating live state
- **AND** the existing 1 MiB and 1024 active field limits MUST hold for every input, seed and intermediate result, even if a later step would reduce the record
