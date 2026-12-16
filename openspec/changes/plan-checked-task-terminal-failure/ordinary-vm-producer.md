# Ordinary VM worker startup and producer custody

This source change covers the threaded ordinary scheduler. The existing
ordinary Task slot is pinned by the one scheduler offer, independently of
the observer lookup; that pin moves unchanged into a supported parked
continuation. It does not remove the public numeric observer registry or
reclaim its historical entries.

A pre-cancelled ordinary offer does not initialize a worker VM. A queue
refusal, worker VM initialization failure, caught Rust worker unwind, or
escaped error on an opted-in fallible body releases offered captures, worker VM,
project and profile pins before publishing a terminal result. Refusal records
Failed; worker failure can yield to already observed cancellation. If linked
children are outstanding, the body result is staged before their final
notification; failure is not lost or published before the descendants finish.
The pending and exact worker-body receipts remain through notification and are
then retired. No change to legacy unproved ordinary Wang-body failure behavior,
to standalone PE semantics, or to already-emitted terminal results.

Planned focused validation: existing exact queue-refusal retention test plus
the accepted-worker startup/pre-cancel fixture. Use only tiny in-memory
programs with the normal threaded VM scheduler. The cross-executor/native gate,
public registry reclamation and general carrier migration remain open.

Parked ordinary Join/Receive keep their original producer on dispatch
refusal and caught suffix unwind. Pending admission borrows live
cancellation under the exact slot lock; Receive stores only the proved
weak identity. Ordinary Task status uses one already-authenticated
observer snapshot, never a scheduling or cancellation owner.
The in-memory linked test checks pending failure until the real child
notification, cancellation inheritance, and unchanged terminal status
through an ordinary alias.

The checked parked Join Send to closed output and empty-close Receive
suffixes use their real diagnostic path. After the suffix has left and its
captures are out of scope, the same producer stages WorkerFailed (or
honors already accepted cancellation); descendants, handoff retirement and
the original diagnostic remain separately accounted for. This does not
change unchecked ordinary fallback or native failure policy. The historical
empty-close witness described its earlier Completed behavior; this
successor has updated the exact test expectation to Failed, with execution
still pending. Both focused controls use real tiny authored channel code.
