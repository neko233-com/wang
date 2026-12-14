## 1. Cancellation at checked return

- [x] Reproduce the native continuation with a staged take and with plain scalar operands.
- [x] Check caller cancellation before consuming the helper return.
- [x] Verify the exact native/VM absence of post-cancel effects and unchanged live join results.
