## 1. ISO entry point

- [x] 1.1 Record a benign VM and native baseline for invalid fields and a valid fractional timestamp.
- [x] 1.2 Specify the supported subset, migration from implicit normalization and compatibility limits.
- [x] 1.3 Implement checked calendar, clock, fraction and offset parsing in Wang and add focused tests.

## 2. Verification

- [x] 2.1 Check the hand-written datetime tests in VM and PE and run isolated invalid-input probes with expected diagnostics.
- [x] 2.2 Compare valid timestamp results with a separate Gregorian oracle and verify the existing datetime/cron example in source, cold archive and PE.
- [x] 2.3 Verify both scoped OpenSpec documents, process cleanup and exact source bindings.
