## 1. Implementation
- [x] 1.1 Share release checks and implement deterministic directional preflight for an explicit record ID.
- [x] 1.2 Add the C entry, header and host guidance without changing wire or ABI layouts.
- [x] 1.3 Add focused Rust declaration/ABI cases and a standalone in-memory C consumer.

## 2. Windows validation
- [x] 2.1 Run the targeted `record_preflight` integration test on the candidate and verify release checks still precede required ID coverage.
- [x] 2.2 Compile `tests/embed-record-preflight.c` against the matching header and candidate import library; run beside its DLL, checking diagnostics, registration and normal import separately.

Foshan Windows: 4 targeted Rust tests. Actual C11 host /std:c11 /utf-8 /W4 /WX with matching Windows DLL EBF3EBFC018A55CBC091B1B1613F600EFC3008E00170A52C474E39F4B765D056 (PID 33268 exit 0). Exact stdout embed record preflight: ok. Normal old import and rejected new required ID checked without invoking any archive.
