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
