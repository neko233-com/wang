## Why

A rejected preserving load restores old globals and checked code, but its candidate initializers currently print into the live host or consume its input before the commit decision.

## What Changes

- Hold checked VM `Io.Print`, `Io.Println`, and `Io.Eprintln` in one bounded, ordered per-candidate buffer until commit.
- Reject `Io.ReadLine` before consulting the host when reached by a provisional hot initializer.
- Drop the VM's inactive old project and globals after successful installation and before flushing candidate output; independent in-flight owners remain valid.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: make the checked VM console publication boundary explicit.

## Impact

No syntax, ABI, native backend, cancellation, logging API, or cold-load change. This is not general external-side-effect rollback, an engine acceptance, or a guarantee that unrelated owners release old code.
