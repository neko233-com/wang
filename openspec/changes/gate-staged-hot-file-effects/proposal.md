## Why

Restoring a previous VM cannot undo a file write, a changed stream cursor, a process-wide setting or a mutation of grants shared with workers. Even querying the native system facade can install its process-global sandbox state.

## What Changes

Reject staged dispatch of the affected builtins on a preserving hot replacement. Move such work to a committed entry. Keep the narrow raw file observations and preserve ordinary first installation and explicit cold loads.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: require commit before touching these file, stream or process operations.

## Impact

Only VM builtin admission changes. No checker or package rewrite, C ABI, archive version, native object or permission changes. No attempt to roll back arbitrary I/O.
