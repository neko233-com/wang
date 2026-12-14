## Private completion source

A delay is a no-body scoped Task. The active deadline node owns one existing pending count and one parent child entry. It does not own a thread or duplicate the waiting continuation's frame; an independently launched continuation already has its own ticket. The same terminal publisher wakes an authenticated captured timer Task just as it wakes any other target.

The VM uses a stable ordered queue guarded by one mutex and Condvar, with Instant deadlines. The freestanding PE queue uses a heap-gated intrusive sorted list, GetTickCount64, and one auto-reset event. A deadline due immediately enters the same order, not inline user code. Equal times are FIFO. Cancellation flags are published before notifying the reactor through the existing sweep, including bound-token and inherited paths; deadline-claim/cancellation must not remove the same node twice. Notification and timed wait cannot lose an earlier registration between sampling a head and sleeping. One worker follows existing cleanup and readiness admission for the continuation; no timer takes a worker lease.

Terminal publishing and waiter dispatch happen outside the timer queue's claim section. Native allocation, service startup, queue registration and parent accounting are checked before publication. The reactor joins the stopped OS thread generation before restart, and drain also checks idle service state. VM unit tests use the common scheduler's wait/tickets and actual private timer source. Native fixtures are emitted by the existing in-tree PE linker from a separately compiled freestanding test-only runtime object; the normal embedded COFF is unchanged.

## Explicitly not shipped

Both test paths are private compilation entries. No hosted timer reactor, no other target builds, no general async state machine, no public timer API, and no change to blocking SleepMs. The eventual checked entry still needs uniform error/admission policy and target/hot checks.
