## Why

An ordered typed wait cannot observe a later slot's proven hard failure
while the first slot is pending. Add one explicit compound terminal rather
than silently changing `await`, `CancelAndJoin` or scoped-tree failure.

## What Changes

- Check `Task.JoinAll(a, b)` only for two original, already admitted
  `Task<int32>` bindings in one fresh, ordinary Win64 source main.
- Return the complete launch-ordered readonly pair, or preserve the first
  hard retirement publication and close the same ledger and worker pool.
- Do not enable generic, arbitrary-width, mixed-helper, cold, host, archive
  or native routes. This does not close C02.
