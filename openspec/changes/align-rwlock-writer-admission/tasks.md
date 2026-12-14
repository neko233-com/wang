## 1. Implementation and verification

- [x] Guard reader/writer admission and racing transitions on VM and Win64.
- [x] Cover immediate probe, timeout withdrawal, shared reads and exclusive writes.
- [x] Run both strict suites and repeated contention on Windows x64 (11 per backend, then 36 RWLock passes per backend).
- [ ] Verify the integrated candidate in CI.
