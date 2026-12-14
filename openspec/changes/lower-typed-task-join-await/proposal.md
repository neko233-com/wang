## Why

The checked await operation treats a Task join exactly like an unrelated user function, leaving no typed representation of the existing readiness dependency for future resumable frames.

## What Changes

- Distinguish the checked Task join forms inside prefix await and execute their shared operand plan in both VM and Cranelift.
- Keep synchronous evaluation, task statuses, cancellation and ownership unchanged. Unrelated joins remain ordinary await operations.
