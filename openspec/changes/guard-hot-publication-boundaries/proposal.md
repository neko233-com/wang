## Why

The interpreter could consume a watcher candidate inside a nested or named host request. A provisional initializer could submit real worker code which continued despite rollback.

## What Changes

Scope watcher publication to the restartable root entry and reject worker admission during preserving candidate initialization. Keep task snapshots and cold initialization unchanged.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: safe root publication and pre-commit job checks.

## Impact

No native plugin, C ABI, scheduler ownership or persistence change. This is not live frame replacement, reversible external I/O or resumable-task hot reload.
