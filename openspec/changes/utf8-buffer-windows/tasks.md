## 1. UTF-8 windows

- [x] Share strict scalar encoding and reject invalid or short writes before mutating bytes.
- [x] Add bounded reads and validator feeds, handling empty windows, sticky UTF-8 errors and retryable window errors.
- [x] Document contracts, packet example and focused boundary tests.
- [x] Verify Windows VM, archive and Win64 native behavior plus scoped OpenSpec checks. See [evidence](verification.md).
