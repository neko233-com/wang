## ADDED Requirements

### Requirement: R12c-committed-host-call — Committed host callback admission

The VM MUST reject attempts to dispatch a checked host-bound `extern fn` via `Host::call_extern` while executing a provisional preserving replacement. It MUST return `E_HOT_RELOAD_UNCOMMITTED_HOST_CALL` before invoking the host, without publishing candidate state. This requirement does not apply to DLL dispatch or other external operations and does not imply general I/O rollback.

#### Scenario: A preserving initializer attempts a registered host callback
- **WHEN** a provisional preserving initializer reaches a registered `extern fn`, including through nested checked module calls
- **THEN** the load rejects before executing the callback, and the installed project, globals and reload count remain unchanged

#### Scenario: A replacement declares a callback but does not invoke it until after installation
- **WHEN** a compatible replacement merely declares a callback, has an untaken callback branch, or preserves a hot global without evaluating its new initializer
- **THEN** those non-executed calls do not block installation
- **AND** a callback in an explicit committed entry is still invoked normally

#### Scenario: A cold load runs a host callback in a global initializer
- **WHEN** the host explicitly cold loads or first loads a program with no previous installation
- **THEN** ordinary host callback dispatch remains available
