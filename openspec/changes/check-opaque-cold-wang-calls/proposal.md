## Why

A cold checked initializer could reach an opaque synchronous Wang call while a required global was unavailable. The dependency scan discarded this uncertainty and allowed the program to reach an uninitialized read.

## What Changes

- Distinguish proven finite Wang calls, non-invoking operations, external boundaries, and opaque synchronous Wang calls.
- Report missing readiness proof only when a required slot is not yet initialized, after prioritizing concrete reads.
- Preserve completed constructive-root proofs and the exact existing first-root adjacency witness.

## Non-goals

No new nullable syntax, change to worker scheduling, or promise about unchecked host or foreign reentry.
