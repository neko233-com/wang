## 1. Checked Panic propagation

- [x] Add the explicit checked API, branch through generated cleanup, and publish Failed separately from Cancelled.
- [x] Preserve existing Panic/Assert hooks outside the checked scope.
- [x] Verify release of captured and cloned Arc state, native/VM status and bytes, and unsupported closure rejection.
