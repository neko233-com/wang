## ADDED Requirements

### Requirement: R12b-hot-publication-boundary — Restartable entry and committed worker admission

A VM MUST consume asynchronous reloads only at a restartable `Vm::run` entry statement with no nested call active. A named host call MUST finish with its originally installed program and leave watcher work pending. A preserving load MUST reject uncommitted worker admission before creating scheduler jobs or task handles.

#### Scenario: An in-flight host request and worker straddle a successful reload
- **WHEN** the watcher publishes while a nested root request is active and a worker holds the old checked project
- **THEN** the nested request finishes in the old module, the restartable entry can publish the compatible candidate afterward, and the old worker retains the original checked module mapping
- **AND** a job started by the new entry captures the new program

#### Scenario: A named host call gets a watcher publication
- **WHEN** a host is executing a named function and the watcher offers a compatible program
- **THEN** the host receives the old call's result, not reload control flow, and the candidate remains pending for a restartable entry

#### Scenario: A provisional initializer launches a worker
- **WHEN** an initializer attempts to submit any Wang task or detached statement during a preserving replacement
- **THEN** the load MUST return `E_HOT_RELOAD_UNCOMMITTED_TASK` before admission and leave the old project and live state installed
- **AND** a later successful committed entry can start work normally

The guard does not roll back arbitrary synchronous external side effects or switch resumable frames between programs.
