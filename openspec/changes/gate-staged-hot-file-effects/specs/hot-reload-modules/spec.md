## ADDED Requirements

### Requirement: R12d-committed-file-effects — Gate file and process builtins during hot initialization

During preserving hot initialization of an installed VM, dispatching `Sys.Fs*`, `Sys.Os*`, `Sys.Exec`, `Io.ReadBytes`, `Io.WriteBytes` or `Fs.*` except `ReadToString`, `Exists`, `ListDir`, `Cwd` and `Canonicalize` MUST fail with `E_HOT_RELOAD_UNCOMMITTED_IO`. The VM MUST check resolved builtins after argument evaluation but before dispatch or lazy registry setup. Imports and existing permissions are unchanged. This is not general I/O rollback.

#### Scenario: A package wrapper reaches the gate
- **WHEN** a staged initializer calls a standard package via an alias and reaches a guarded builtin
- **THEN** its runtime diagnostic MUST identify the canonical builtin and its checked source span
- **AND** the installation MUST fail without exposing the operation or replacing the installed program, live hot state, module policy or reload count

#### Scenario: The first error belongs to an argument
- **WHEN** an argument fails before a guarded builtin is reached
- **THEN** the original argument failure MUST take precedence over this admission rule

#### Scenario: Rejected replacement followed by a valid replacement
- **WHEN** a compatible program reads an ordinary file through `Fs.ReadToString`, skips an untaken write branch and retains a hot global without rerunning its initializer
- **THEN** it MUST be able to commit and use its permitted writes afterwards
- **AND** cold loading, including a preserving first installation with no old program, MUST retain normal builtin behavior

#### Scenario: An embedded host installs a candidate that would inspect shared file state
- **WHEN** a previously loaded engine receives a checked archive whose initializer calls even a read-like `Sys.Fs` operation
- **THEN** hot loading MUST reject it before entering the shared file registry and keep the old code callable
- **AND** a compatible archive that makes this call only after commitment MUST remain usable
