## Why

Waiting for all logical tasks does not confirm that their worker threads
have returned. An explicit terminal step is needed before a Windows
native host can reason about retirement of its Wang worker pool.

## What Changes

- Keep actual OS worker join handles with the queue's unique sender.
- Give only the top-level VM that created its scheduler a consuming,
  opt-in terminal operation. Existing worker clones and attached VMs
  have queue access, not shutdown authority.
- Keep the existing logical task, timer, test-local I/O and reload
  behavior. No C ABI, archive, native loader or DLL unload change.

## Capabilities

- Modified: `hot-reload-modules`.