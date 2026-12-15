## ADDED Requirements

### Requirement: Bounded checked Windows rebuilds

The explicit Win64 native build session MUST check current local source and configuration on each build request, reusing only the frontend's proved checked program. It MUST use the in-tree self-linker without running an image, hook, Git or external compiler. It MUST stage output privately and report only its actual PE and pack file. Other build modes remain unchanged.

#### Scenario: Same process, repeated and edited local input

- **WHEN** a session starts for one trusted ordinary local package at a new direct-child output path and receives valid bounded build frames
- **THEN** an unchanged verified graph may be reused for another actual link, and a checked reachable body edit is compiled into the new PE
- **AND** the session requests no plugins, target/compiler overrides or persistent object cache

#### Scenario: A frame has an ordinary type-check error

- **WHEN** a later frame fails while checking source
- **THEN** it performs no staging, linking or publication for that frame and leaves the previously published PE and pack bytes unchanged

#### Scenario: Publishing a staged artifact fails

- **WHEN** publishing an already linked pair fails after committing one file, or private stage cleanup fails
- **THEN** the session reports the fault and does not claim atomic multi-file publication or continue to replace uncertain output
