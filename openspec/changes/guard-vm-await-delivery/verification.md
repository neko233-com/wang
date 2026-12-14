# Focused VM evidence

Windows x64 MSVC on Foshan, isolated tree based on `32f3109`. This test
injects inconsistent in-memory certificates **after** checking. It does not
claim that the source checker accepted an invalid Wang program.

## Regression

Before the fix, with the new test only:

```powershell
cargo test -j2 --locked --offline -p wang-core --lib p01_vm_join_delivery_cannot_fall_back_or_be_replayed
```

Exit 101: the wrong second binding ID let the fallback Join succeed and the
parent reported success rather than failure. Both real targets had already
published before their respective consumers ran, so the test does not depend
on blocking or timeout behavior.

## After the fix

```powershell
cargo test -j2 --locked --offline -p wang-core --lib scheduler::resume_tests:: -- --skip private_local_io_completes_and_cancels_real_held_tasks_without_a_worker_lease
openspec validate guard-vm-await-delivery --strict
```

12 passed, 0 failed, 1 pre-existing ignored lifecycle test, 89 filtered.
The focused group excludes a separate private I/O fixture. Existing reflection
dead-code warnings remain. Both Cargo process handles exited and the test
executable was no longer running.

The new test launches a real two-step Wang continuation on a single worker.
A queued probe runs while it is parked on the last target, observing the
unpublished parent and an Arc held by the observer, capture and spill. A
valid second delivery emits one channel item. Wrong ID, a retagged synchronous
operation, a missing binding and a second copy of the same await all fail the
waiter's scope with no output, no extra worker, no retained frame and no
target failure. The separate ordinary caller still returns true from its
synchronous Join. Existing tests also cover cancellation, terminal precedence,
repeated PCs, nested branches and local deadline starts.

No general typed return, native parity, full-suite, release or other-platform
claim. Revert this change to restore the previous VM behavior; no stored
format or call site requires migration.
