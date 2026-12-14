## Why

Win64 native tests currently execute one generated image per file via Command::output.
There is no execution deadline or ownership of descendants. A stuck image or inherited
pipe can block the worker forever. Lost or malformed statuses can also be reported
as invented test failures.

## What Changes

Atomically bind each generated test process and descendants to a private Windows Job.
Allow a positive, optional per-image runtime budget. Preserve completed suite output
and report supervision failures as file errors, not case results.

## Capabilities

### Modified Capabilities

- `testing-runner`: specify Win64 native file isolation and optional execution limits.

## Impact

Only the Win64 native test CLI and its target-specific dependency on the already locked
windows-sys. No generated runtime, VM, standalone executable, public ABI or CI changes.
