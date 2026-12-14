## 1. Checked pair and ownership

- [x] 1.1 Capture the checked pair, operand order and exact payload proof.
- [x] 1.2 Share cancellation and no-missed-wake readiness across both Windows executors, with no per-wait thread.
- [x] 1.3 Preserve scope refusal and fail closed for unsupported shapes/modes.

## 2. Local proof

- [x] 2.1 Reproduce the baseline's missing native lowering and observable cancelled index.
- [x] 2.2 Test exact VM/PE outcomes, actual parking/worker return, and existing caller migration.
- [x] 2.3 Normalize the Windows runtime object and validate the change.
