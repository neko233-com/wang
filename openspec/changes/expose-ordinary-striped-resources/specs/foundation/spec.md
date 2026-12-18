## ADDED Requirements

### Requirement: Explicit Win64 ordinary striped resource commands

The Win64 ordinary striped producer MUST require one plain direct source leaf, disjoint exact roots, a stable namespace, a single exact asset ID and 2–16 ordered expected nonempty stripe fingerprints.
It MUST preflight source, stage and total possible publication ceilings before touching the store.
Exact retained rows MAY be reused only from the explicitly pinned predecessor.

#### Scenario: Explicit A/B reuse and read

- GIVEN an exact expected plan whose new first stripe differs and second stripe is unchanged
- WHEN the producer seals B with the independently pinned A receipt and the caller explicitly admits B
- THEN A remains unchanged, B reports reuse of the verified second stripe, and a cross-file read returns only the complete verified range

#### Scenario: Before-read or later-stripe refusal

- GIVEN a malformed or under-budget request, or a valid range whose second stripe fails verification
- WHEN the caller requests bytes through the new reader
- THEN no asset bytes are written to stdout and no store file is written

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** It MUST NOT replace an immutable incumbent or activate the result; success MUST identify an exported candidate receipt digest.
- **AND** The reader MUST take the exact caller-approved striped receipt digest, namespace, asset, nonempty range up to 1 MiB, and separate aggregate touched payload and proof byte ceilings.
- **AND** It MUST NOT consult a current pointer, derive its own trusted receipt pin, or fall back to V2 or any other reader.
