## ADDED Requirements

### Requirement: Source-watch path discovery binds the selected root input to the attempt

The watched path MUST use the same root discovery, explicit-file entry rules and profile validation as an ordinary source invocation. A root observation SHALL come from the bytes passed to decoding or a confirmed missing manifest at the selected synthetic root. Neither a pre-attempt poll nor a post-attempt reread SHALL supersede this observation.

#### Scenario: The first actual or synthetic root changes before snapshot capture
- **WHEN** a selected manifest is replaced or a previously absent root manifest appears after discovery
- **THEN** the next poll MUST notice that edit and a successful checked retry MUST agree with an ordinary cold build

#### Scenario: A poll value is restored before recording a different checked input
- **WHEN** polling sees B, the checked attempt reads C and the file returns to B before recording the result
- **THEN** another attempt SHALL be due even at equal length and timestamp, including a checked hit where an explicit file keeps its invoked entry

#### Scenario: The current root causes a setup or checked rejection
- **WHEN** the current tracked root produces a malformed manifest, unknown or denied profile, loader failure or checker failure
- **THEN** the previous checked program SHALL remain usable, unchanged rejected bytes SHALL NOT spin, and a repair restoring the pre-attempt poll bytes SHALL retry without relaxing authorization

#### Scenario: An unsuccessful discovery reaches a different manifest
- **WHEN** failure occurs while examining an untracked nearer manifest
- **THEN** the root receipt MUST NOT add the new path to the active retry graph, fall back past the bad manifest or replace the prior checked program
