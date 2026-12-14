## Why
Direct native builds remove the C++ compiler dependency. Engine data needs predictable column layout and value copying before further SIMD work.

## What Changes
- **BREAKING** Retire the exporter and its CLI flags. Existing source-based game packaging must pin the preceding revision.
- Add int32x4 values, checked byte access and a Wang column library.

## Impact
CLI, checker, interpreter, Cranelift, built-in catalog and native gates. No replacement Android or Apple host ABI is implied.
