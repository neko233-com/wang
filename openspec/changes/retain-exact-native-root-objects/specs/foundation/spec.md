## ADDED Requirements

### Requirement: Bounded exact native cache across independent checked build roots

The opt-in ordinary Win64 native cache MUST admit an object only after
fresh whole-root checking and selection of the existing supported backend.
It MUST bind an authenticated hit to the complete exact checked input and
compiler settings. Stable root placement MUST NOT grant authority to reuse
an object. Cache lookups, stages and disk occupancy MUST remain bounded
without scanning or interpreting project-defined cache paths.

#### Scenario: Edit in one declared dependency closure

- GIVEN two distinct admitted roots with warm entries and only one consuming a declared dependency
- WHEN that dependency's body changes and both roots are freshly checked
- THEN the consuming root MUST miss and refresh its own cache way, while the unchanged co-resident root MAY reuse its exact COFF and reflection without code generation

#### Scenario: Corruption, stage pressure or broken source

- GIVEN malformed cache bytes, occupied staging slots, or an error in the current source graph
- WHEN the user repeats the opt-in build
- THEN corrupt entries MUST miss, unavailable staging MUST NOT overwrite existing entries, and a failed check MUST NOT reuse any old object
