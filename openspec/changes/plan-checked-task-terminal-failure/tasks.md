## 1. Current evidence

- [x] 1.1 Record the existing ordinary, scoped and opt-in cases from Windows VM and default self-linked PE.
- [x] 1.2 Clarify the current user-facing boundary without changing any implementation.

## 2. Future implementation gate

- [ ] 2.1 Prove checked failure exits and initialized-owner cleanup for the first unlinked and linked cases without changing the ordinary failure hook.
- [ ] 2.2 Verify terminal observation, effect ordering, cancellation and scope membership on the same Windows source in both executors.
- [ ] 2.3 Change ordinary behavior only for the proven scope after review; publish the remaining boundaries and migration behavior.
