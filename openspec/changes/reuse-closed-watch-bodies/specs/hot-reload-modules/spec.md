## ADDED Requirements

### Requirement: Closed scalar body reuse after a source-watch leaf edit

A filesystem source-watch attempt MAY replay in-process checked body slots for proven closed scalar functions only after fresh dependency resolution and authorization. It MUST check changed and unsupported bodies and rerun whole-project proofs. Reuse MUST NOT keep old programs alive, copy IR, admit failed checks or widen permissions.

#### Scenario: Body-only edit with closed unchanged functions

- **WHEN** one plain function-only non-entry leaf changes only within its function body spans, while ordered module/link identities, other source bytes, active authorization and actual lock digests match
- **THEN** unchanged private closed signed 64-bit function bodies MAY replay identical checked type and resolution slots only at the same dense expression IDs. Fresh declarations, dirty bodies, global proofs and VM publication MUST be used.

#### Scenario: Graph, effect or slots change

- **WHEN** the load or proof cannot verify the replay boundary, a dense range no longer matches, or a dirty body invalidates a transitive effect proof
- **THEN** the watcher MUST check fresh or reject as the cold checker would. A previous receipt MUST NOT hide a diagnostic or authorize publication.
