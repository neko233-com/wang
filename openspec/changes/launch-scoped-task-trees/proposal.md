## Why

Ordinary Wang tasks do not own their descendants. Process exit drains work globally, but joining an ordinary parent still allows its descendants to keep running.

## What Changes

- Add explicit Task.LaunchScoped linkage within a task with a handle, with nonblocking terminal propagation in VM and Cranelift.
- Join a scoped tree only after its linked descendants finish; propagate cancellation requests down, and unsuccessful cancellation outcomes up.
- Keep existing unlinked launches unchanged. Do not claim general failure unwinding or a new async scheduler.
