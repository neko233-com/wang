On Win64 MSVC, the channel path can get a short guard from the same ledger
mutex as the actual root close. Authority comes only from a real running
ordinary StdHost worker with the current Task identity, the same weak close
signal and a live ordinary ledger row. Merely holding the channel handle
does not acquire authority over its peer.

Acquire channel state first and the worker's ledger second, only once a
transfer is ready. Pop cannot allocate. Send takes the ledger guard only
when the actual deque has a spare backing slot, not merely when logical
capacity is free. A sender that waited on a full queue has this spare slot
once a peer removes an item, because dequeue does not shrink backing.
A different ready send that would grow backing stays on the earlier path;
this change does not reserve backing preemptively.

The winning transfer mutates the queue before releasing the ledger guard;
the close path publishes its flag under that same guard. Release both
locks before any notification, value conversion or destruction, error
reporting, callback or condition wait. Existing ledger holders do not
take a channel lock. The test-only fence releases its locks before waiting
and acknowledges only a deliberate controller release.

Worker error return, terminal publication, body and capture release, and
ticket retirement keep their existing separate order and checks. The
existing polling cadence and root grace are not wall-clock, release or
quiescence guarantees.
