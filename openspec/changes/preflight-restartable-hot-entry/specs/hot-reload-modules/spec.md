## ADDED Requirements

### Requirement: Restartable VM publication validates the application entry before installation

The VM MUST resolve a checked application entry in its entry module and require zero arguments or one `[string]` argument before installing a pending generation on a restartable `main` frame. Direct library installation for named hosted calls MUST NOT require an application entry.

#### Scenario: An approved library or an incompatible entry is offered to a running application
- **WHEN** a checked pending project has no entry-module `main`, a different single parameter type, or more than one parameter
- **THEN** the VM rejects it before candidate initialization, policy changes, state migration or a commit notice, resumes the previous statement, and leaves the installed generation and reload count unchanged
- **AND** source publication reports `E_HOT_RELOAD_ENTRY` with the entry problem

#### Scenario: A valid application follows a rejected offer
- **WHEN** a subsequent offer passes the entry and existing installation checks
- **THEN** the same VM restarts with the new entry, receives the host arguments when requested, preserves compatible hot values, and increments the reload count once
- **AND** the slot and VM retain no obsolete project ownership after replacement or rejection and the last active frame exits, absent independent owners

#### Scenario: Named hosted calls do not require a main routine
- **WHEN** an embedder explicitly loads or reloads a library with only named functions
- **THEN** the VM can execute those functions without requiring `main`, while `run` reports a missing entry
