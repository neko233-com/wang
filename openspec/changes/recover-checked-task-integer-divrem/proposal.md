## Why

A named ordinary worker could use the existing checked task failure route for a closed assertion
but not when a closed helper performed 64-bit integer division or remainder. The latter dropped
out of the checked proof before either executor could use its existing numeric failure path.

## What Changes

Admit exact `int64` and `uint64` division/remainder in already eligible checked task leaves by
using the shared division descriptor. The Windows source VM and default self-linked Win64 PE
keep their existing execution and cleanup paths. No change to the runtime ABI or scheduler.
