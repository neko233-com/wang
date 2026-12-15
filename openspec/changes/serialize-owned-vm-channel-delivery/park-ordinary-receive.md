# Park one checked ordinary VM receive

The Windows x64 MSVC fresh-main VM may split an exact, checked ordinary
`Task.Launch` relay with immutable `Channel<int64>` input and output:
`let n = input.Receive(); output.TrySend(n);`. It uses distinct real slots, one
listener per empty input, and the original pre-evaluated captures. Other shapes,
aliases, ready-at-entry inputs or unproved authority keep the old path before
taking captures. No new API, serialized instruction, host ABI or PE path is
introduced.

The real worker transfers its existing frame, pending and body obligations to a
private registration and returns. Send or channel close can enqueue one
readiness check for that exact armed epoch. Readiness is not a reservation:
if another receiver has drained the FIFO, the check rearms under the input gate
and returns without waiting. A ready check moves one checked value, or reports
the existing closed-and-empty receive error at the original call. The suffix
only attempts the existing nonblocking send.

Channel state precedes receiving Task state and the owning ledger. Cancellation
before the gated dequeue leaves contents unchanged; a later cancellation does
not undo a committed receive. The winning actor unlinks only that registration,
and all frame releases, notifications and scheduler commands are outside those
gates. An already queued hint holds its own retirement tail even if there is no
frame left to run. No extra worker, wait thread, timer, or production polling
is used by the admitted relay.

The pending Core check uses one actual owned worker on source and independently
reopened ABI 2. It proves that another ordinary job runs during the wait,
a competing receiver consumes the first hint, and the rearmed relay forwards
one subsequent value. It separately checks ordinary cancellation with a queued
hint and owning-root cancellation while armed. It is not a full F3 sign-off:
arbitrary bodies, multiple parked receivers per input, other payloads, native,
hosted and explicit resumable paths remain outside this tranche. Not yet run.
