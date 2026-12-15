## Context

The structured VM executes a checked while instruction once and repeats
its condition internally. Statement polling does not run again when the
body has no instructions. Polling inside a condition's helper could
interrupt an old request and is not an acceptable substitute.

## Decisions

1. Extract the existing publication block in `interp.rs` into one private
   method. Keep its slot admission restricted to restartable main at
   call depth one. Continue to use the same mode, policy, error handling
   and reload sentinel.
2. Enter the first condition through the ordinary statement poll. Arm a
   later check only following a completed true condition and a completed
   body whose checked executable prefix is empty. On the next iteration
   check cancellation first. Do not inspect source text or callback names.
3. Preserve existing behavior for false exit, nonempty bodies, named
   functions, nested calls and initialization. There is no polling inside
   expressions, effectful callbacks or an unfinished request.

## Validation and limits

`crates/wang-core/tests/hot_condition_boundary.rs` uses an in-process host
that queues checked programs without reentering the VM. Each request loop
is finite. Check exact output order, migrated counters, commit/rejection,
pending work, and weak ownership after the last active frame. The valid
library refusal uses a checked hosted program without application main.

No watcher timing, external requests, worker retirement, native plugin
unloading, suspended-frame migration or generic service availability claim.
Reverting this scoped change restores the previous polling cadence.
