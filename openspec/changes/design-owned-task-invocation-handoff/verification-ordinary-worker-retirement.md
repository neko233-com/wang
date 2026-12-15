# Ordinary worker retirement on standalone Win64

The isolated private two-worker case and default Win64 PE both passed on Foshan [W98](../../../docs/windows-w98-validation.md). This covers ordinary workers only; the boundaries below still apply.

## Contract

The default freestanding ordinary CreateThread family uses one private,
intrusive worker lease alongside the observer record, at the tail of the
same allocation. Only ordinary admission allocates the offset-zero wrapper;
timer and resumable records keep their original layout and allocation size.
The start parameter and ready/claimed list are wrapper pointers throughout,
with no base-to-wrapper cast, extra allocation, observable handle, public
ABI, compiler or cache-key change.

- Publish the original CreateThread handle, its actual out-TID, one
  non-reusable ordinary birth, and physical debt together under the heap
  gate. Refusal with no returned handle creates no physical debt.
- Publish the existing logical outcome after generated body/capture cleanup,
  as before. Logical Join never waits on or closes a Win32 handle. Only
  transfer the lease after terminal delivery has been dispatched.
- A reaper claims one exact lease under the gate, authenticates the TID from
  that held original handle, and performs Wait and Close outside the gate.
  A same-number current TID only permits a zero wait, not a blocking wait
  or a claim based on the number. The zero wait can distinguish a terminated
  predecessor whose numeric TID was reused.
- A real signal plus successful sole Close permits clearing physical debt.
  An authenticated nonblocking timeout with no Close has no side effect
  and requeues the original lease. An unproved owner, OS wait/close failure,
  or bounded shutdown timeout never becomes a successful receipt. Terminate
  the existing standalone drain with an explicit nonzero diagnostic if its
  physical release cannot be proved. No kill, reopen, or duplicate close.
- Detached task records can be freed at reaping after their last possible
  access, not on the still-running trampoline. Handled observer records
  remain process-lifetime as before. Ordinary admissions also probe a
  bounded number of retired leases, so steady workloads need not wait
  for process shutdown to release completed workers.

This does not repair unchecked ordinary TLS install/clear, pre-admission
capture rollback, abnormal body exits or signal recovery. An unproved
activation is not marked Done, so an earlier user Join on it is not a
bounded interruption guarantee. Resumable activations, hosted runtimes,
timer scheduling, process preemption, and registry reclamation remain
separate. No global timeout for healthy active work is introduced.

## Small Windows qualification

1. Regenerate **only** the stock freestanding FS object from this exact
   source with the existing guarded x64 MSVC and authenticated legacy stack
   merge. The closed source set adds ordinary_worker_retire_fs.inc to the
   W96 FS set, alongside runtime.c, deadline_runtime_fs.inc,
   deadline_queue.inc, local_io_fs.inc, clock_us.h, and plugin_windows.inc.
   Validate true COFF and default imports; do not copy the old FS object
   forward. Types, Sync and Log are unchanged.
2. One normal no-plugin Console build/run of task_ordinary_worker_retire.wang
   on the matching qualified default CLI. Expect 24 stdout bytes
   (handled, joined, detached, each LF), empty stderr, exit 0. The
   source checks repeatable Join, terminal status, and the caller's retained
   Arc value/strong count. Ordinary app output alone does not prove physical
   release.
3. Separately compile only private_ordinary_worker_retire_runtime.c with
   the same code path and local observation guard. Link only its exact object
   plus the authenticated legacy stack, using the checked-in private C
   selector if read-only closure requalifies the actual objects. No stock
   FS/CRT, no historical failure replay. Run once with a pre-enrolled
   Windows Job, finite external deadline and two raw streams: receive
   200 LF then send byte a; receive 201 LF then send byte b and
   close stdin; require 202 LF, empty stderr, natural exit 0/dual EOF and
   zero active processes. Markers are emitted only by the root-owned real
   wait claim after logical pending is zero; until the corresponding byte,
   the real worker is in its return tail. Final marker additionally checks
   two independent real signal/Close receipts, one detached record free,
   no remaining lease debt, and a still-valid handled observer. Pure
   hypothetical receipt decisions never invoke Windows or alter ownership.
