# Windows x64 validation plan (not run)

Compile only the two exact f2_result_reader_hop selector cases plus the existing f2_result_strong_temporaries unproved-inline-reference control in a shared test producer. The former asserts original checked Result slot 1 and exact resolved private reader identity. The negative controls are checker-only and do not execute.

Use one frozen ordinary CLI to run tests/fixtures/result-reader-stat-check.wang in source VM, pack it and run in an independently isolated archive-only ABI 2 directory, then self-link without plugins and run the real AMD64 PE. The retained owner count is one after both results. The original Err(-77) skips the success mark and leaves trace 12. Ok contains 14,009, with trace 123. The output is exactly 19 bytes, five LF rows (-77, 12, 14009, 123, 1), SHA-256 2C068FE4757CCAF278C6BC3F8A7BF0D7E46168EB0F8E9188E0FD4261BC34A9BA.

No dynamic, cross-module, recursive, asynchronous, fatal Trap, general borrow, or FFI claim.
