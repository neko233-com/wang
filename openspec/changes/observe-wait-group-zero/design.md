## Context

The VM uses an initially zero `AtomicI64`. Its atomic updates and
observations are sequentially consistent. The old Windows implementation
used a 32-bit counter and an initially clear auto-reset event, signaled
only from `done`. That event records a transition, not the current state.

## Goals / Non-Goals

Match the observable zero condition for valid groups. Do not add a
cancellation policy, a generation ticket, new handle errors or permission
to share mutable objects. This is not a new public contract for underflow
or overflow.

## Decisions

- Give each existing, never-reused slot a separate stable wait-group
  record, using the barrier's static SRW lock and condition variable
  model. This costs 6 KiB of zero-initialized storage for the same 256 shared slots on
  x64, not an extra 256 handles. It needs no per-group event, heap allocation or helper thread.
- In the same exclusive critical section, apply each delta as unsigned
  64-bit arithmetic, matching the VM's counter bits without C signed
  overflow. Only zero matters. Wake all on a transition to zero. A
  successful observer acquires the same lock after the final update.
- Sleep while nonzero. Recheck under the lock after wakeup, recomputing
  the remaining monotonic budget. Never pass the infinite sentinel.
  A wait API error other than timeout ends the sleep loop; only an
  observed zero can return success. A manual-reset event alone would
  still need the same counter and ordering proof.
- Keep callers responsible for completing all observations before
  adding work for the next round. An overlapping new round has no
  independent old-round success token.

## Risks / Trade-offs

The existing finite sync table, invalid-handle envelopes and extreme
duration behavior of other backends are separate concerns. No fairness,
absolute latency, POSIX or general shared-write proof is implied. The
Windows Sync object must be regenerated from the same source as the
candidate before measuring native behavior.
