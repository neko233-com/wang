## ADDED Requirements

### Requirement: Private ordinary Windows Task retention baseline

A Windows x64 MSVC test MUST distinguish admitted scheduler work from existing terminal Task registry records, using ordinary checked Wang source in the source VM and an observed PE with the same Cranelift object as the unmodified default PE. The probe MUST NOT alter ownership, manufacture Task records or expose a Wang API.

#### Scenario: One parked task followed by ordinary sequential jobs

- **GIVEN** a channel handshake holds one admitted task open while the Wang root verifies it is not done
- **WHEN** the root releases it, joins it, keeps a functional alias through 128 subsequent ordinary launches and joins, and the actual generated main drains
- **THEN** the held snapshot contains one admitted obligation and one non-terminal record, and both after-drain snapshots contain no admitted obligations and 129 terminal registry records
- **AND** the ordinary source VM and default PE preserve exact output and success, the instrumented PE preserves ordinary stdout, and none of those counts claims to measure reachable aliases.