## Design

Construct the opcode from checked Call resolution and nominal Task type. Project one operand (the method receiver or the existing static function's sole argument) and the original call span. VM and Cranelift each evaluate that operand once and use the same existing blocking join delivery boundary. User-defined and collection Join retain generic synchronous await.

There are no resumable frames, subscriptions, new syntax or scheduler behavior in this change. Stable behavior is runtime equivalence, not a serialized executable IR promise.

## Separate future endpoint for scheduled typed results (planned)

This is not an extension of the blocking Join lowering above. The checked
`CheckedTypedLaunch` and `CheckedTypedAwait` records and existing one-shot Int32
root prove only their exact producer/consumer sites. The sealed Win64 native
root submits one worker and synchronously observes its private ticket.
Neither root implementation is a general scheduled typed endpoint.

The planned endpoint should bind these roles before either VM or Cranelift
runs the caller:

- **Caller and callee proof.** Bind the checked generation, owner/call site,
  exact qualified callee, and capture/result layouts to one checked contract.
  The runtime compares those bindings before admitting work. No guessed
  target, dynamic carrier, Bool Join or capability from a prior generation
  can satisfy the proof.
- **Admission and custody.** Stage the captures in checked order. Only an
  accepted offer transfers them to a scheduler-owned activation. Refusal
  releases only initialized staging, exactly once, with no worker or
  result exposed. The consumer receives an independent observer, not
  ownership of the scheduled activation or its captures.
- **Suspend and deliver.** A checked await registers its exact continuation
  with that observer, or consumes an already-published terminal. A pending
  await gives the worker slot back. Publish one tagged Completed, Failed, or
  Cancelled outcome only after the settled activation releases its local
  ownership and drains linked descendants. Only Completed carries a checked
  result. Resume at most once; late duplicates and revoked generations
  cannot deliver into the resumed caller.

Before enabling a new route, verify the same acceptance/refusal, parked slot,
terminal ordering and result ownership in the VM and real standalone Win64
output. Keep unsupported paths denied without fallback. This plan defines no
stable host/C ABI or serialized frame format, and does not enable typed
scheduling, ABI 2, hosted linking or other platforms.

## Win64 native readiness and prospective owner (not enabled)

The guarded freestanding primitive `wang_task_i32_poll_ready_v1` is
compiler-private and only for the physical one-shot startup owner. The high
32 bits are the typed readiness/status tag; tag 8 means Pending and carries
zero data. Existing tagged Completed carries the original signed Int32
bits in the low 32; Failed, Cancelled, and state/owner errors carry zero
data and may not enter the continuation. No tag or payload is a Boolean
Join result, pointer, continuation address, or scheduling grant.

Before a natural thread signal, the poll reads only the startup-owned
original handle and uses a zero-timeout wait. A timed-out poll neither
reads the worker's candidate value nor takes the heap gate, and leaves the
owner in debt of the original handle. A signalled handle is rechecked by
the existing zero-grace drain, which closes that exact handle and clears the
owner before delivering any terminal. Unexpected wait failures do not
close or guess about the handle. A second poll after a terminal has no
usable handle. Timeout/cancellation policy remains in the physical owner,
not the poll mechanism.

A native consumer must be selected by the exact original authorized
source Build, checked scalar continuation and whole-image Win64 FS gates
before introducing any reference to this symbol. Its separate internal
startup owner owns one bounded typed frame with an exact resume PC, live
mask and distinct signed result slot. A checked generated start thunk
evaluates the prefix and returns the frame to that owner on acceptance;
it does not wait inside a compiled Wang stack. The owner can wait on the
original handle with its existing finite budget, without busy polling.
It may fresh-call the checked resume thunk at most once and only after
authenticating a Completed result for this exact offer, generation,
continuation and frame. Refused, cancelled, failed and contradictory
outcomes never execute the suffix; timeout and unknown outcomes retain
the existing exact cancellation/drain and terminal debt handling. The
existing synchronous native path, typed deadline, archives, hosted/plugin
and C Embed paths are not routed through this protocol.

No default runtime or linker enables `WANG_WIN64_TYPED_READY_V1` or imports
the poll. Do not expose the consumer before a separately approved MSVC
asset build from the exact reviewed inputs with the canonical Win64 FS
flags (/Brepro included), this explicit compile definition, and the usual
ml64 chkstk assembly and COFF merge. Keep the macro-off stock object
unchanged. Require the exact qualified object/selection and proof of the
actual symbol, ordinary unmodified lane and closed owner before activation.
At acceptance prove pending before physical exit, completed signed Int32
(including a negative value), failed/cancelled, rejection and non-replay;
a logically published value alone is not retirement. The source has not
been built or executed and does not provide native suspension.

The source owner bridge uses the existing typed CRT startup. Generated
main is a codegen-only trampoline, not a Wang call frame: its two local
thunks have fixed dense Int32 spill offsets, with the signed resume result
passed separately. The C owner allocates/clears the bounded frame, calls
the pure prefix, admits the original worker, waits once on its exact
handle after a Pending packet, and clears the frame on return and on
failures handled by the C owner before it invokes the fatal path. An
integrity failure inside the retirement helper can terminate the process
before the owner regains control; it does not guarantee a pre-exit frame
scrub. The existing machinery retains the original cleanup debt on such
failure, with no fabricated retirement or resumption. Only natural
thread retirement and the Completed tag enter the resume thunk, now on
a fresh activation.

The compiler checks the exact digest of the same embedded FS runtime role
that the existing typed linker uses, plus the required strong code symbols.
The reviewed hash slot is deliberately absent until conventional
qualification. The existing typed dispatcher checks the frame proof only
when the adjacent admission declines; a recognized frame without the pin
is refused before output. The capability is unavailable with stock assets.
No output, altered default object, or runtime claim is made by these
source changes.
