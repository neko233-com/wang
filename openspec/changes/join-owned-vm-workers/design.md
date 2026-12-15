## Ownership and ordering

A native VM records an owned or attached scheduler. For a terminal
shutdown it consumes the idle owning VM, which cannot start another
top-level invocation. Ordinary jobs and resumes only share a queue Arc.
They can dispatch valid descendants until their existing tickets and
terminal notifications finish. Existing deadline reactor idle/join
and the test-only local I/O idle path are left intact.

The pool gate serializes submission, worker growth and terminal removal
of the single sender and the join handles. Disconnection and joins occur
outside the lock. Work refusal is finished outside the gate too because
its terminal notifications can submit more work. There is no joining in
Drop, and the worker path cannot wait for or join itself.

## Hosting boundary

The consuming API does not change normal VM entry or asynchronous
publication. It waits for finite, cooperative work rather than cancelling
or bounding arbitrary host code. The optional receipt is pool accounting,
not an unload proof. The existing Windows host also needs watcher join,
a proof for every early return, decisions for TCP/FFI and caller TLS, and
a conservative loader fallback before changing native module retirement.
Those integrations are not enabled in this change.

## Verification plan

Use only the focused Windows MSVC `interp::owned_workers` group. Start a
real one-worker VM; a finite, previously accepted checked Wang parent
launches an ordinary linked child and joins it, growing the pool. Verify
the child's checked signal and both joined workers. A separate ordinary
timer case exercises the same existing idle service path. No standalone
host DLL or legacy behavior is executed.