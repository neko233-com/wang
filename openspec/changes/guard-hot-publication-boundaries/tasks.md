## 1. Atomic publication

- [x] Protect nested and named calls from watcher control flow.
- [x] Reject job admission before a preserving candidate can commit, without changing cold loading.
- [x] Preserve existing worker program ownership when publishing a compatible replacement.

## 2. Verification

- [x] Reproduce in-flight interruption and rejected worker publication.
- [x] Verify old and new module numbers with real in-flight work and repeated rejected initializers.
- [x] Document the boundary and its non-goals.
