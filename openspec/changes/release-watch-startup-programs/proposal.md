## Why

The CLI source and archive runners and the native plugin host passed a
clone of the initial checked program to the VM. The launch frame still
owned the original until the long-running application returned, even
after a replacement committed and the last old request finished.

## What Changes

- Capture source-watch observations before transferring the build's
  program. Move the initial archive program into each existing VM.
- Preserve all logs, policy, publication and rollback behavior. A source
  publication message describes an offered candidate, not a commit.
- Check ownership during a finite same-process source handoff.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: launch ownership and retirement.

## Impact

Only CLI and native plugin launch code, a private CLI unit test and
documentation. No public API, ABI, archive, runtime or scheduler change.
