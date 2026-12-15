## Why

The self-linked Win64 filesystem used GetCurrentDirectoryA as the sandbox root, mixed those bytes with Wang UTF-8 in comparisons and returned them through JSON strings. A failed query could instead normalize an empty buffer to a drive root. Converting only the final display text would leave access decisions and temporary file creation working on a different name.

## What Changes

- Freeze the ordinary drive-absolute root from the strict wide cwd. Keep resolution, lexical display and error strings in Wang UTF-8. Use checked wide paths for metadata, set-cwd, the test-only root hook, temporary creation and inventory.
- For operations still using narrow file APIs, accept only exact Windows file-code-page round trips of the already checked name. Fail before any write on conversion or argument failure; keep both names distinct for two-path calls.
- Add one paired consumer and host-oracle procedure. This composes with, and revises the root boundary of, the preceding read-only inventory change.

## Impact

No new Wang API, layout, metadata ABI, runtime domain, permission or VM behavior. Programs relying on a truncated path, lossy code-page alias, incomplete temporary name or implicit drive-root fallback must handle the documented refusal. The path-valued operations require a fresh matching Types object and CLI. This does not certify general Unicode I/O, the recursive deletion walker, filesystem races or other targets.
