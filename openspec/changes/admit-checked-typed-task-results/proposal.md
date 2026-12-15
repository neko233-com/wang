## Why

A nominal `Task` currently publishes status only. Direct async value calls evaluate synchronously; detached or status-only launches cannot erase the declared result. The private signed 32-bit completion cell does not yet provide a checked launch, scheduler execution, or typed wait.

## What Changes

- Keep `Task` and Boolean `Join` unchanged. Reserve contextual `let pending: Task<int32> = Task.Launch(worker, input);` followed by `await pending` as the first typed case of the existing task syntax.
- Enable this source only with the shared checked launch/await, real owned scheduler delivery, and an execution-domain gate in one integration. Do not enable a checker-only dialect.
- First admitted consumer: fresh Win64 MSVC one-shot VM source root, with a direct checked scalar leaf and an owned bounded wait. Archive, hot/watch, embed, worker wait and native/AOT admission remain refused until independently implemented.
