## Why

A scoped worker Panic can currently be logged as a successful VM task, or terminate the entire standalone native program. Returning through the native test hook is also insufficient: it can execute statements after the failure.

## What Changes

Add explicit `Task.LaunchFallible` for scoped Panic recovery over a checked synchronous call closure. Publish an immutable Failed outcome and an observable diagnostic while preserving existing launching and generic failure hooks.
