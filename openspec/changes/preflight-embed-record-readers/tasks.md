## 1. Implementation
- [x] 1.1 Share release checks and implement deterministic directional preflight for an explicit record ID.
- [x] 1.2 Add the C entry, header and host guidance without changing wire or ABI layouts.
- [x] 1.3 Add focused Rust declaration/ABI cases and a standalone in-memory C consumer.

## 2. Windows validation
- [ ] 2.1 Run the targeted `record_preflight` integration test on the candidate and verify release checks still precede required ID coverage.
- [ ] 2.2 Compile `tests/embed-record-preflight.c` against the matching header and candidate import library; run beside its DLL, checking diagnostics, registration and normal import separately.
