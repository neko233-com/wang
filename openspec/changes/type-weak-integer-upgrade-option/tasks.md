## 1. Implementation

- [x] Reproduce the accepted raw expired result on the stable VM and actual Windows PE.
- [x] Add one owned, nonboxed checked Option carrier and use the existing weak acquisition.
- [x] Integrate typed Some/None matching, synchronous argument/return ownership and cleanup.
- [x] Migrate direct tracked callers and reject unsupported payloads and transports.

## 2. Evidence

- [x] Check pointer identity, retain counts, both guard paths and live/expired behavior.
- [x] Verify source, archive and real Win64; preserve scalar carrier behavior.
