## Why

The invocation-handoff design needs a focused witness for what normal accepted Task launches already do. Existing resumable ownership tests are not evidence for ordinary synchronous worker arguments.

## What Changes

- Add a Windows tests-only checked source witness for ordered scalar operands around a borrowed or fresh owned Arc in an ordinary Task launch.
- Compare accepted execution of that source in the VM and default self-linked PE using a channel handoff, exact argument effects and Arc counts.
- No production ownership, retirement, admission-denial, worker-initialization, runtime artifact, ABI, or public API change.

## Capabilities

- coroutines: test witness for the accepted path of ordinary typed Task invocations.