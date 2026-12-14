## ADDED Requirements

### Requirement: R10-windows-consumer-embed — Limited BlackEngine Windows player ABI evidence

The repository MUST supply an opt-in Windows x64 probe that reads the requested BlackEngine checkout and uses only the published Embed ABI to run the archive's real base-player entries. It MUST not change the consumer checkout or rely on generated C++ or compiler-private layouts. This evidence does not cover actual BlackEngine packaging, project gameplay, graphics or successful state migration.

#### Scenario: An independent host consumes the real Windows base-player entry
- **WHEN** the current Wang CLI builds the real `src/windows_player.wang` into a source archive and an independently compiled Windows host loads it with the matching Embed DLL
- **THEN** the host verifies opaque class calls and lifetime, integer transitions, float presentation time, and a bounded geometry sequence
- **AND** rejection of a damaged archive does not stop the installed code from updating its existing class state
